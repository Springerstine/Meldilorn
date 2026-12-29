// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Docker adapter. ADR-0008 ships Podman and Docker.
//! The image is local and pinned by digest. Argv uses `--pull=never`.
//! Escape tests for Docker are required before this adapter ships.
//! The core checks the permission list before it calls this adapter.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
#[cfg(test)]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use meldi_core::{
    confirm_scratch_mount, CheckedStart, ContainerRuntime, ModuleStartPlan, ModuleStdioPipes,
    PathHoldPlan, SandboxPort,
};

use crate::argv::{digest_matches, module_run_argv};

pub struct DockerAdapter;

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
static FORCE_BAD_ARGV: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
pub(crate) fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().expect("lock")
}

impl SandboxPort for DockerAdapter {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, start: &CheckedStart) -> Result<u64, String> {
        start_runtime(start.plan())
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        attach_runtime()
    }

    fn stop_module(&mut self, generation: u64) -> Result<(), String> {
        stop_generation(generation)
    }
}

#[allow(dead_code)]
pub(crate) fn has_running() -> bool {
    STATE
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|_| ()))
        .is_some()
}

/// Local image reference. The digest pin is required.
#[allow(dead_code)]
pub(crate) fn docker_image_ref(name: &str, digest: &str) -> Result<String, String> {
    meldi_core::local_image_ref(name, digest)
}

fn start_runtime(plan: &ModuleStartPlan) -> Result<u64, String> {
    if plan.runtime() != ContainerRuntime::Docker {
        return Err("runtime mismatch".to_string());
    }
    confirm_scratch_mount(plan.scratch_host())?;
    ensure_scratch(plan.scratch_host())?;
    confirm_local_image(plan.image().name(), plan.image().digest())?;
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("meldi-d-{}-{}", std::process::id(), seq);
    let generation = reserve_state(&name)?;
    let mut reserved = ReserveGuard {
        name: name.clone(),
        generation,
        armed: true,
    };
    let argv_name = argv_name_for_start(&name);
    let argv = match module_run_argv(plan, &argv_name) {
        Ok(argv) => argv,
        Err(err) => {
            reserved.clear()?;
            return Err(err);
        }
    };
    let output = Command::new("docker")
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(output) if output.status.success() => {}
        Ok(_) => {
            reserved.clear()?;
            return Err("docker start failed".to_string());
        }
        Err(_) => {
            reserved.clear()?;
            return Err("docker missing".to_string());
        }
    }
    reserved.armed = false;
    spawn_host_kill(name, generation, plan.kill_secs());
    Ok(generation)
}

fn reserve_state(name: &str) -> Result<u64, String> {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    let mut guard = lock_state()?;
    if guard.is_some() {
        return Err("module already running".to_string());
    }
    *guard = Some(RunState {
        name: name.to_string(),
        generation,
        attach: None,
    });
    Ok(generation)
}

fn argv_name_for_start(name: &str) -> String {
    #[cfg(test)]
    {
        if FORCE_BAD_ARGV.load(Ordering::Relaxed) {
            return "-bad".to_string();
        }
    }
    name.to_string()
}

fn lock_state() -> Result<std::sync::MutexGuard<'static, Option<RunState>>, String> {
    STATE.lock().map_err(|_| "lock".to_string())
}

struct ReserveGuard {
    name: String,
    generation: u64,
    armed: bool,
}

impl ReserveGuard {
    fn clear(&mut self) -> Result<(), String> {
        self.armed = false;
        clear_reserved(&self.name, self.generation)
    }
}

impl Drop for ReserveGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = clear_reserved(&self.name, self.generation);
        }
    }
}

fn clear_reserved(name: &str, generation: u64) -> Result<(), String> {
    let mut guard = lock_state()?;
    let newer_same_name = guard
        .as_ref()
        .is_some_and(|state| state.name == name && state.generation != generation);
    if guard
        .as_ref()
        .is_some_and(|state| state.generation == generation && state.name == name)
    {
        *guard = None;
    }
    drop(guard);
    if newer_same_name {
        return Ok(());
    }
    kill_and_remove(name)
}

fn attach_runtime() -> Result<ModuleStdioPipes, String> {
    let (name, generation) = {
        let mut guard = lock_state()?;
        let Some(state) = guard.as_mut() else {
            return Err("no stdio".to_string());
        };
        if state.attach.is_some() {
            return Err("missing pipe".to_string());
        }
        (state.name.clone(), state.generation)
    };
    let (child, pipes) = crate::podman::attach_container_stdio("docker", &name, generation)?;
    let mut guard = lock_state()?;
    let Some(state) = guard.as_mut() else {
        drop_attach(child);
        return Err("no stdio".to_string());
    };
    if state.name != name || state.generation != generation {
        drop_attach(child);
        return Err("no stdio".to_string());
    }
    state.attach = Some(child);
    Ok(pipes)
}

pub(crate) fn stop_generation(generation: u64) -> Result<(), String> {
    let state = {
        let mut guard = lock_state()?;
        match guard.as_ref() {
            Some(state) if state.generation == generation => guard.take(),
            _ => None,
        }
    };
    let Some(mut state) = state else {
        return Ok(());
    };
    if let Some(child) = state.attach.take() {
        drop_attach(child);
    }
    match kill_and_remove(&state.name) {
        Ok(()) => Ok(()),
        Err(err) => {
            if let Ok(mut guard) = lock_state() {
                if guard.is_none() {
                    *guard = Some(state);
                }
            }
            Err(err)
        }
    }
}

pub(crate) fn stop_if_generation(generation: u64, name: &str) -> Result<(), String> {
    let matches = STATE.lock().ok().is_some_and(|guard| {
        guard
            .as_ref()
            .is_some_and(|state| state.generation == generation && state.name == name)
    });
    if matches {
        stop_generation(generation)
    } else {
        Ok(())
    }
}

fn drop_attach(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn spawn_host_kill(name: String, generation: u64, kill_secs: u64) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(kill_secs));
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
            if kill_and_remove(&name).is_ok() {
                if let Ok(mut guard) = STATE.lock() {
                    if guard
                        .as_ref()
                        .is_some_and(|state| state.generation == generation)
                    {
                        *guard = None;
                    }
                }
            }
        }
    });
}

fn kill_and_remove(name: &str) -> Result<(), String> {
    let kill = Command::new("docker")
        .args(["kill", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "docker missing".to_string())?;
    let rm = Command::new("docker")
        .args(["rm", "-f", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "docker missing".to_string())?;
    if container_gone(name)? {
        return Ok(());
    }
    if kill.status.success() && rm.status.success() {
        return Ok(());
    }
    Err("docker stop failed".to_string())
}

fn container_gone(name: &str) -> Result<bool, String> {
    let output = Command::new("docker")
        .args(["inspect", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "docker missing".to_string())?;
    if output.status.success() {
        return Ok(false);
    }
    if output_says_gone(&output.stdout) || output_says_gone(&output.stderr) {
        return Ok(true);
    }
    Err("docker inspect failed".to_string())
}

fn output_says_gone(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    text.contains("no such container")
        || text.contains("no container with")
        || text.contains("does not exist")
        || text.contains("no such object")
}

fn ensure_scratch(path: &str) -> Result<(), String> {
    confirm_scratch_mount(path)?;
    let dir = Path::new(path);
    let meta = fs::symlink_metadata(dir).map_err(|_| "bad scratch".to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("bad scratch".to_string());
    }
    Ok(())
}

fn confirm_local_image(name: &str, digest: &str) -> Result<(), String> {
    let output = Command::new("docker")
        .args([
            "image",
            "inspect",
            "--format",
            "{{.Id}} {{range .RepoDigests}}{{.}} {{end}}",
            "--",
            name,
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
        .any(|item| digest_matches(item, digest))
    {
        Ok(())
    } else {
        Err("digest mismatch".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::podman::{
        prepare_echo_fixture, prepare_escape_fixture, runtime_ready, wait_for_escape_out,
    };
    use meldi_core::{
        call_stdio, plan_granted_path, start_checked, Approval, AuditPort, AuditRow,
        ContainerRuntime, LocalImage, ModuleApproval, ModuleStartPlan, PermissionManifest,
        SandboxTier,
    };
    use std::fs;
    use std::process::Command;

    struct MemoryAudit {
        rows: Vec<AuditRow>,
    }

    impl MemoryAudit {
        fn new() -> Self {
            Self { rows: Vec::new() }
        }
    }

    impl AuditPort for MemoryAudit {
        fn append(&mut self, row: AuditRow) -> Result<(), meldi_core::AuditError> {
            self.rows.push(row);
            Ok(())
        }
    }

    fn manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            methods: vec!["echo".to_string()],
            sandbox_backends: vec!["podman".to_string(), "docker".to_string()],
        }
    }

    fn dummy_plan() -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Docker, image, false, "docker", "echo")
            .expect("plan")
    }

    #[test]
    fn docker_refuses_a_podman_plan() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        let plan = ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "docker", "echo")
            .expect("plan");
        assert_eq!(
            start_runtime(&plan).expect_err("mismatch"),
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
        let err = start_runtime(&dummy_plan()).expect_err("missing");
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
        let plan = dummy_plan();
        let held = manifest();
        let bound = ModuleApproval::bind(Approval::Deny, &held, &plan);
        let mut audit = MemoryAudit::new();
        let err = start_checked(
            &bound,
            &held,
            false,
            &plan,
            &mut adapter,
            &mut audit,
            "owner",
        )
        .expect_err("deny");
        assert_eq!(err, meldi_core::ModuleGateError::OwnerDenied);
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
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let mut adapter = DockerAdapter;
        let held = manifest();
        let bound = ModuleApproval::bind(Approval::Allow, &held, &plan);
        let mut audit = MemoryAudit::new();
        let generation = start_checked(
            &bound,
            &held,
            false,
            &plan,
            &mut adapter,
            &mut audit,
            "owner",
        )
        .expect("start");
        let report = wait_for_escape_out(&fixture.scratch);
        let _ = adapter.stop_module(generation);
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
            .args(["rmi", "-f", "--", &fixture.image_name])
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
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let mut adapter = DockerAdapter;
        let held = manifest();
        let bound = ModuleApproval::bind(Approval::Allow, &held, &plan);
        let mut audit = MemoryAudit::new();
        let reply = call_stdio(
            &bound,
            &held,
            false,
            &plan,
            &mut adapter,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n",
            (&mut audit, "owner"),
        )
        .expect("echo");
        assert!(reply.contains("ping"), "{reply}");
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("docker")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
    }

    fn clear_test_state() {
        if let Ok(mut guard) = STATE.lock() {
            *guard = None;
        }
    }

    fn current_generation() -> Option<u64> {
        STATE
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|state| state.generation))
    }

    #[test]
    fn argv_fail_after_reserve_clears_docker_state() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; argv-failure test did not run and is not a pass");
        }
        clear_test_state();
        let fixture = prepare_echo_fixture("docker");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Docker,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        FORCE_BAD_ARGV.store(true, Ordering::Relaxed);
        let err = start_runtime(&plan).expect_err("argv");
        FORCE_BAD_ARGV.store(false, Ordering::Relaxed);
        assert_eq!(err, "bad container name");
        assert!(!has_running());
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("docker")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
    }

    #[test]
    fn stop_of_a_gone_docker_container_is_ok() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; gone-container test did not run and is not a pass");
        }
        clear_test_state();
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-d-already-gone".to_string(),
            generation: 11,
            attach: None,
        });
        stop_generation(11).expect("already gone");
        assert!(!has_running());
    }

    #[test]
    fn kill_and_remove_surfaces_a_missing_runtime() {
        let err = kill_and_remove("meldi-d-x");
        // docker is present on this host; a gone name is Ok.
        if runtime_ready("docker") {
            err.expect("already gone");
        } else {
            assert_eq!(err.expect_err("missing"), "docker missing");
        }
    }

    #[test]
    fn stale_docker_cleanup_does_not_stop_the_current_container() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        clear_test_state();
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-d-current".to_string(),
            generation: 9,
            attach: None,
        });
        stop_if_generation(3, "meldi-d-old").expect("stale name");
        stop_generation(3).expect("stale generation");
        assert_eq!(current_generation(), Some(9));
        stop_generation(9).expect("own generation");
        assert!(!has_running());
    }

    #[test]
    fn failed_docker_start_removes_container_after_timer_cleared_slot() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("docker") {
            panic!("docker absent; cleanup test did not run and is not a pass");
        }
        clear_test_state();
        let fixture = prepare_echo_fixture("docker");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Docker,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let generation = start_runtime(&plan).expect("start");
        let name = STATE
            .lock()
            .expect("lock")
            .as_ref()
            .expect("state")
            .name
            .clone();
        *STATE.lock().expect("lock") = None;
        clear_reserved(&name, generation).expect("cleanup");
        assert!(container_gone(&name).expect("inspect"));
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-d-newer".to_string(),
            generation: generation.saturating_add(1),
            attach: None,
        });
        clear_reserved(&name, generation).expect("stale cleanup");
        assert_eq!(current_generation(), Some(generation.saturating_add(1)));
        clear_test_state();
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("docker")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
    }
}
