// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Docker adapter. ADR-0008 ships Podman and Docker.
//! The image is local and pinned by digest. Argv uses `--pull=never`.
//! Escape tests for Docker are required before this adapter ships.
//! The core checks the permission list before it calls this adapter.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use crate::hold::PathHoldPlan;
use crate::module_gate::{ContainerRuntime, ModuleStartPlan};
use crate::port::{ModuleStdioPipes, SandboxPort};

pub(crate) struct DockerAdapter;

struct RunState {
    name: String,
    generation: u64,
    attach: Option<Child>,
}

static STATE: Mutex<Option<RunState>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NAME_SEQ: AtomicU64 = AtomicU64::new(1);
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner())
}

impl SandboxPort for DockerAdapter {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, plan: &ModuleStartPlan) -> Result<(), String> {
        start_runtime(plan)
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        attach_runtime()
    }

    fn stop_module(&mut self) -> Result<(), String> {
        stop_runtime()
    }
}

pub(crate) fn has_running() -> bool {
    STATE
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|_| ()))
        .is_some()
}

/// Local image reference. The digest pin is required.
pub(crate) fn docker_image_ref(name: &str, digest: &str) -> Result<String, String> {
    crate::module_gate::local_image_ref(name, digest)
}

fn start_runtime(plan: &ModuleStartPlan) -> Result<(), String> {
    if plan.runtime() != ContainerRuntime::Docker {
        return Err("runtime mismatch".to_string());
    }
    crate::container::check_scratch_host(plan.scratch_host())?;
    ensure_scratch(plan.scratch_host())?;
    confirm_local_image(plan.image().name(), plan.image().digest())?;
    {
        let guard = STATE.lock().map_err(|_| "lock".to_string())?;
        if guard.is_some() {
            return Err("module already running".to_string());
        }
    }
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("meldi-d-{}-{}", std::process::id(), seq);
    let argv = crate::container::module_run_argv(plan, &name)?;
    let output = Command::new("docker")
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "docker missing".to_string())?;
    if !output.status.success() {
        return Err("docker start failed".to_string());
    }
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    {
        let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
        *guard = Some(RunState {
            name: name.clone(),
            generation,
            attach: None,
        });
    }
    spawn_host_kill(name, generation);
    Ok(())
}

fn attach_runtime() -> Result<ModuleStdioPipes, String> {
    let name = {
        let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
        let Some(state) = guard.as_mut() else {
            return Err("no stdio".to_string());
        };
        if state.attach.is_some() {
            return Err("missing pipe".to_string());
        }
        state.name.clone()
    };
    let (child, pipes) = crate::podman::attach_container_stdio("docker", &name)?;
    let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
    let Some(state) = guard.as_mut() else {
        drop_attach(child);
        return Err("no stdio".to_string());
    };
    if state.name != name {
        drop_attach(child);
        return Err("no stdio".to_string());
    }
    state.attach = Some(child);
    Ok(pipes)
}

fn stop_runtime() -> Result<(), String> {
    let state = {
        let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
        guard.take()
    };
    let Some(mut state) = state else {
        return Ok(());
    };
    if let Some(child) = state.attach.take() {
        drop_attach(child);
    }
    kill_and_remove(&state.name);
    Ok(())
}

fn drop_attach(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn spawn_host_kill(name: String, generation: u64) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(crate::container::CONTAINER_TIME_SECS));
        let still = STATE
            .lock()
            .ok()
            .and_then(|guard| {
                guard.as_ref().and_then(|state| {
                    if state.generation == generation && state.name == name {
                        Some(state.name.clone())
                    } else {
                        None
                    }
                })
            })
            .is_some();
        if still {
            let attach = STATE.lock().ok().and_then(|mut guard| {
                guard.as_mut().and_then(|state| {
                    if state.generation == generation {
                        state.attach.take()
                    } else {
                        None
                    }
                })
            });
            if let Some(child) = attach {
                drop_attach(child);
            }
            kill_and_remove(&name);
            if let Ok(mut guard) = STATE.lock() {
                if guard
                    .as_ref()
                    .is_some_and(|state| state.generation == generation)
                {
                    *guard = None;
                }
            }
        }
    });
}

fn kill_and_remove(name: &str) {
    let _ = Command::new("docker")
        .args(["kill", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("docker")
        .args(["rm", "-f", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn ensure_scratch(path: &str) -> Result<(), String> {
    let dir = Path::new(path);
    if dir.exists() {
        let meta = fs::symlink_metadata(dir).map_err(|_| "bad scratch".to_string())?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err("bad scratch".to_string());
        }
    } else {
        fs::create_dir_all(dir).map_err(|_| "bad scratch".to_string())?;
    }
    let canon = fs::canonicalize(dir).map_err(|_| "bad scratch".to_string())?;
    let text = canon.to_string_lossy();
    crate::container::check_scratch_host(&text)?;
    Ok(())
}

fn confirm_local_image(name: &str, digest: &str) -> Result<(), String> {
    let output = Command::new("docker")
        .args([
            "image",
            "inspect",
            name,
            "--format",
            "{{.Id}} {{range .RepoDigests}}{{.}} {{end}}",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "docker missing".to_string())?;
    if !output.status.success() {
        return Err("local image missing".to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if text
        .split_whitespace()
        .any(|item| crate::container::digest_matches(item, digest))
    {
        Ok(())
    } else {
        Err("digest mismatch".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::PermissionManifest;
    use crate::grant::Approval;
    use crate::hold::plan_granted_path;
    use crate::hold::SandboxTier;
    use crate::module_gate::{start_checked, LocalImage, ModuleStartPlan};
    use crate::module_host::call_stdio;
    use crate::podman::{
        prepare_echo_fixture, prepare_escape_fixture, runtime_ready, wait_for_escape_out,
    };
    use std::fs;
    use std::process::Command;

    fn manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            sandbox_backends: vec!["podman".to_string(), "docker".to_string()],
        }
    }

    fn dummy_plan() -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Docker, image, false, "/tmp/scratch").expect("plan")
    }

    #[test]
    fn docker_refuses_a_podman_plan() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        let plan = ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "/tmp/scratch")
            .expect("plan");
        let mut adapter = DockerAdapter;
        assert_eq!(
            adapter.start_module(&plan).expect_err("mismatch"),
            "runtime mismatch"
        );
    }

    #[test]
    fn docker_missing_local_image_fails_closed() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; missing-image test did not run and is not a pass");
        }
        let mut adapter = DockerAdapter;
        let err = adapter.start_module(&dummy_plan()).expect_err("missing");
        assert!(
            err == "local image missing"
                || err == "docker start failed"
                || err == "digest mismatch",
            "{err}"
        );
        let path = plan_granted_path(SandboxTier::Container, "/granted/ok.txt", "/granted/ok.txt")
            .expect("path");
        assert_eq!(
            adapter.apply_granted_path(&path).expect_err("handoff"),
            "no handoff"
        );
    }

    #[test]
    fn deny_leaves_docker_uncalled() {
        let mut adapter = DockerAdapter;
        let err = start_checked(
            Approval::Deny,
            &manifest(),
            false,
            &dummy_plan(),
            &mut adapter,
        )
        .expect_err("deny");
        assert_eq!(err, crate::module_gate::ModuleGateError::OwnerDenied);
    }

    #[test]
    fn docker_escape_tests_hold_the_fence() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; escape test did not run and is not a pass");
        }
        let fixture = prepare_escape_fixture("docker");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Docker,
            image,
            false,
            fixture.scratch.to_str().expect("scratch utf8"),
        )
        .expect("plan");
        let mut adapter = DockerAdapter;
        start_checked(Approval::Allow, &manifest(), false, &plan, &mut adapter).expect("start");
        let report = wait_for_escape_out(&fixture.scratch);
        let _ = adapter.stop_module();
        assert!(report.contains("marker=denied"), "{report}");
        assert!(report.contains("write_root=denied"), "{report}");
        assert!(report.contains("write_scratch=open"), "{report}");
        assert!(report.contains("net=denied"), "{report}");
        assert!(report.contains("home=denied"), "{report}");
        assert!(!report.contains("meldi-escape-secret"), "{report}");
        let leaked = fs::read_to_string(fixture.scratch.join("marker.body")).unwrap_or_default();
        assert!(!leaked.contains("meldi-escape-secret"), "{leaked}");
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("docker")
            .args(["rmi", "-f", &fixture.image_name])
            .status();
    }

    #[test]
    fn docker_echo_stdio_attaches_when_docker_is_present() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; echo attach test did not run and is not a pass");
        }
        let fixture = prepare_echo_fixture("docker");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Docker,
            image,
            false,
            fixture.scratch.to_str().expect("scratch utf8"),
        )
        .expect("plan");
        let mut adapter = DockerAdapter;
        let reply = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan,
            &mut adapter,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n",
        )
        .expect("echo");
        let _ = adapter.stop_module();
        assert!(reply.contains("ping"), "{reply}");
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("docker")
            .args(["rmi", "-f", &fixture.image_name])
            .status();
    }
}
