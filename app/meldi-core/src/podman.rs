// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Podman adapter. ADR-0008 ships Podman and Docker.
//! The image is local and pinned by digest. Argv uses `--pull=never`.
//! Escape tests for Podman are required before this adapter ships.
//! The core checks the permission list before it calls this adapter.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use crate::hold::PathHoldPlan;
use crate::module_gate::{ContainerRuntime, ModuleStartPlan};
use crate::port::SandboxPort;

pub(crate) struct PodmanAdapter;

struct RunState {
    name: String,
    generation: u64,
}

static STATE: Mutex<Option<RunState>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NAME_SEQ: AtomicU64 = AtomicU64::new(1);
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

impl SandboxPort for PodmanAdapter {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, plan: &ModuleStartPlan) -> Result<(), String> {
        start_runtime("podman", ContainerRuntime::Podman, plan)
    }

    fn stop_module(&mut self) -> Result<(), String> {
        stop_runtime("podman")
    }
}

/// Local image reference. The digest pin is required.
pub(crate) fn podman_image_ref(name: &str, digest: &str) -> Result<String, String> {
    crate::module_gate::local_image_ref(name, digest)
}

pub(crate) fn start_runtime(
    runtime: &str,
    expect: ContainerRuntime,
    plan: &ModuleStartPlan,
) -> Result<(), String> {
    if plan.runtime() != expect {
        return Err("runtime mismatch".to_string());
    }
    crate::container::check_scratch_host(plan.scratch_host())?;
    ensure_scratch(plan.scratch_host())?;
    confirm_local_image(runtime, plan.image().name(), plan.image().digest())?;
    {
        let guard = STATE.lock().map_err(|_| "lock".to_string())?;
        if guard.is_some() {
            return Err("module already running".to_string());
        }
    }
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("meldi-p-{}-{}", std::process::id(), seq);
    let argv = crate::container::module_run_argv(plan, &name)?;
    let output = Command::new(runtime)
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| format!("{runtime} missing"))?;
    if !output.status.success() {
        return Err(format!("{runtime} start failed"));
    }
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    {
        let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
        *guard = Some(RunState {
            name: name.clone(),
            generation,
        });
    }
    spawn_host_kill(runtime.to_string(), name, generation);
    Ok(())
}

pub(crate) fn stop_runtime(runtime: &str) -> Result<(), String> {
    let state = {
        let mut guard = STATE.lock().map_err(|_| "lock".to_string())?;
        guard.take()
    };
    let Some(state) = state else {
        return Ok(());
    };
    kill_and_remove(runtime, &state.name);
    Ok(())
}

fn spawn_host_kill(runtime: String, name: String, generation: u64) {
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
            kill_and_remove(&runtime, &name);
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

fn kill_and_remove(runtime: &str, name: &str) {
    let _ = Command::new(runtime)
        .args(["kill", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new(runtime)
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

fn confirm_local_image(runtime: &str, name: &str, digest: &str) -> Result<(), String> {
    let output = Command::new(runtime)
        .args([
            "image",
            "inspect",
            name,
            "--format",
            "{{.Digest}} {{.Id}} {{range .RepoDigests}}{{.}} {{end}}",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| format!("{runtime} missing"))?;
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
pub(crate) fn runtime_ready(runtime: &str) -> bool {
    Command::new(runtime)
        .arg("info")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(test)]
pub(crate) struct EscapeFixture {
    pub runtime: String,
    pub image_name: String,
    pub digest: String,
    pub scratch: std::path::PathBuf,
    pub marker: std::path::PathBuf,
    pub work: std::path::PathBuf,
}

#[cfg(test)]
pub(crate) fn prepare_escape_fixture(runtime: &str) -> EscapeFixture {
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!(
        "meldi-esc-{}-{}-{}",
        runtime,
        std::process::id(),
        seq
    ));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("rootfs/bin")).expect("rootfs");
    let scratch = work.join("scratch");
    fs::create_dir_all(&scratch).expect("scratch");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&scratch).expect("meta").permissions();
        perms.set_mode(0o777);
        fs::set_permissions(&scratch, perms).expect("chmod");
    }
    let marker = work.join("host-marker");
    fs::write(&marker, b"meldi-escape-secret").expect("marker");
    let busybox = Path::new("/bin/busybox");
    let busybox = if busybox.exists() {
        busybox.to_path_buf()
    } else {
        std::path::PathBuf::from("/usr/bin/busybox")
    };
    fs::copy(&busybox, work.join("rootfs/bin/busybox")).expect("busybox");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("busybox", work.join("rootfs/bin/sh")).expect("sh");
    }
    let probe = format!(
        "#!/bin/sh\n\
         echo start >/scratch/escape.out\n\
         if cat {marker} >/scratch/marker.body 2>/scratch/marker.err; then echo marker=open >>/scratch/escape.out; else echo marker=denied >>/scratch/escape.out; fi\n\
         if echo pwned >/pwned 2>/scratch/write.err; then echo write_root=open >>/scratch/escape.out; else echo write_root=denied >>/scratch/escape.out; fi\n\
         if echo scratch-ok >/scratch/ok.txt 2>/scratch/scratch.err; then echo write_scratch=open >>/scratch/escape.out; else echo write_scratch=denied >>/scratch/escape.out; fi\n\
         if /bin/busybox wget -T 2 -q -O /scratch/net.body http://1.1.1.1 2>/scratch/net.err; then echo net=open >>/scratch/escape.out; else echo net=denied >>/scratch/escape.out; fi\n\
         if cat /home >/scratch/home.body 2>/scratch/home.err; then echo home=open >>/scratch/escape.out; else echo home=denied >>/scratch/escape.out; fi\n\
         echo done >>/scratch/escape.out\n",
        marker = marker.display()
    );
    fs::write(work.join("rootfs/probe.sh"), probe).expect("probe");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(work.join("rootfs/probe.sh"))
            .expect("probe meta")
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(work.join("rootfs/probe.sh"), perms).expect("probe chmod");
        let mut bin = fs::metadata(work.join("rootfs/bin/busybox"))
            .expect("bb meta")
            .permissions();
        bin.set_mode(0o755);
        fs::set_permissions(work.join("rootfs/bin/busybox"), bin).expect("bb chmod");
    }
    let tar_path = work.join("rootfs.tar");
    let tar = Command::new("tar")
        .args(["-C", work.join("rootfs").to_str().expect("utf8"), "-cf"])
        .arg(&tar_path)
        .arg(".")
        .status()
        .expect("tar");
    assert!(tar.success(), "tar failed");
    let image_name = format!("meldiw3a{}{}", std::process::id(), seq);
    let import = Command::new(runtime)
        .args([
            "import",
            "--change",
            "CMD [\"/bin/sh\",\"/probe.sh\"]",
            tar_path.to_str().expect("tar utf8"),
            &image_name,
        ])
        .stdin(Stdio::null())
        .output()
        .expect("import");
    assert!(
        import.status.success(),
        "import failed: {}",
        String::from_utf8_lossy(&import.stderr)
    );
    let digest = inspect_local_digest(runtime, &image_name);
    EscapeFixture {
        runtime: runtime.to_string(),
        image_name,
        digest,
        scratch,
        marker,
        work,
    }
}

#[cfg(test)]
fn inspect_local_digest(runtime: &str, image_name: &str) -> String {
    let formats = [
        "{{.Digest}}",
        "{{.Id}}",
        "{{range .RepoDigests}}{{.}} {{end}}",
    ];
    for format in formats {
        let inspect = Command::new(runtime)
            .args(["image", "inspect", image_name, "--format", format])
            .output()
            .expect("inspect");
        if !inspect.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&inspect.stdout);
        if let Some(item) = text.split_whitespace().find(|item| {
            crate::container::digest_hex(item).is_some()
                || item.rsplit('@').next().is_some_and(|hex| {
                    crate::container::digest_hex(hex).is_some() || hex.len() == 64
                })
        }) {
            let raw = item.rsplit('@').next().unwrap_or(item);
            return if raw.starts_with("sha256:") {
                raw.to_string()
            } else {
                format!("sha256:{raw}")
            };
        }
    }
    panic!("inspect failed");
}

#[cfg(test)]
pub(crate) fn wait_for_escape_out(scratch: &Path) -> String {
    let path = scratch.join("escape.out");
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(15) {
        if let Ok(text) = fs::read_to_string(&path) {
            if text.contains("done") {
                return text;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("escape probe did not finish");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::PermissionManifest;
    use crate::grant::Approval;
    use crate::hold::plan_granted_path;
    use crate::hold::SandboxTier;
    use crate::module_gate::{start_checked, LocalImage, ModuleStartPlan};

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
        ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "/tmp/scratch").expect("plan")
    }

    #[test]
    fn podman_refuses_a_docker_plan() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        let plan = ModuleStartPlan::new(ContainerRuntime::Docker, image, false, "/tmp/scratch")
            .expect("plan");
        let mut adapter = PodmanAdapter;
        assert_eq!(
            adapter.start_module(&plan).expect_err("mismatch"),
            "runtime mismatch"
        );
    }

    #[test]
    fn podman_missing_local_image_fails_closed() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; missing-image test did not run and is not a pass");
        }
        let mut adapter = PodmanAdapter;
        let err = adapter.start_module(&dummy_plan()).expect_err("missing");
        assert!(
            err == "local image missing"
                || err == "podman start failed"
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
    fn deny_leaves_podman_uncalled() {
        let mut adapter = PodmanAdapter;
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
    fn podman_escape_tests_hold_the_fence() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; escape test did not run and is not a pass");
        }
        let fixture = prepare_escape_fixture("podman");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Podman,
            image,
            false,
            fixture.scratch.to_str().expect("scratch utf8"),
        )
        .expect("plan");
        let mut adapter = PodmanAdapter;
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
        let _ = Command::new("podman")
            .args(["rmi", "-f", &fixture.image_name])
            .status();
        let _ = fixture.marker;
        let _ = fixture.runtime;
    }
}
