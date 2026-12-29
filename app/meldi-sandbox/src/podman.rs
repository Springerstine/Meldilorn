// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Podman adapter. ADR-0008 ships Podman and Docker.
//! The image is local and pinned by digest. Argv uses `--pull=never`.
//! Escape tests for Podman are required before this adapter ships.
//! The core checks the permission list before it calls this adapter.

use std::fs;
use std::io::Read;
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

use crate::argv::{container_name_ok, digest_matches, module_run_argv};

pub struct PodmanAdapter;

struct RunState {
    name: String,
    generation: u64,
    attach: Option<Child>,
}

static STATE: Mutex<Option<RunState>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NAME_SEQ: AtomicU64 = AtomicU64::new(1);
const STDERR_DRAIN_MAX: usize = 4096;
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());
#[cfg(test)]
static FORCE_BAD_ARGV: AtomicBool = AtomicBool::new(false);

impl SandboxPort for PodmanAdapter {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, start: &CheckedStart) -> Result<u64, String> {
        start_runtime("podman", ContainerRuntime::Podman, start.plan())
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        attach_runtime("podman")
    }

    fn stop_module(&mut self, generation: u64) -> Result<(), String> {
        stop_generation("podman", generation)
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
pub(crate) fn podman_image_ref(name: &str, digest: &str) -> Result<String, String> {
    meldi_core::local_image_ref(name, digest)
}

pub(crate) fn start_runtime(
    runtime: &str,
    expect: ContainerRuntime,
    plan: &ModuleStartPlan,
) -> Result<u64, String> {
    if plan.runtime() != expect {
        return Err("runtime mismatch".to_string());
    }
    confirm_scratch_mount(plan.scratch_host())?;
    ensure_scratch(plan.scratch_host())?;
    confirm_local_image(runtime, plan.image().name(), plan.image().digest())?;
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("meldi-p-{}-{}", std::process::id(), seq);
    let generation = reserve_state(&name)?;
    let mut reserved = ReserveGuard {
        runtime: runtime.to_string(),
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
    let output = Command::new(runtime)
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(output) if output.status.success() => {}
        Ok(_) => {
            reserved.clear()?;
            return Err(format!("{runtime} start failed"));
        }
        Err(_) => {
            reserved.clear()?;
            return Err(format!("{runtime} missing"));
        }
    }
    reserved.armed = false;
    spawn_host_kill(runtime.to_string(), name, generation, plan.kill_secs());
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
    runtime: String,
    name: String,
    generation: u64,
    armed: bool,
}

impl ReserveGuard {
    fn clear(&mut self) -> Result<(), String> {
        self.armed = false;
        clear_reserved(&self.runtime, &self.name, self.generation)
    }
}

impl Drop for ReserveGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = clear_reserved(&self.runtime, &self.name, self.generation);
        }
    }
}

fn clear_reserved(runtime: &str, name: &str, generation: u64) -> Result<(), String> {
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
    kill_and_remove(runtime, name)
}

pub(crate) fn attach_runtime(runtime: &str) -> Result<ModuleStdioPipes, String> {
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
    let (child, pipes) = attach_container_stdio(runtime, &name, generation)?;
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

pub(crate) fn stop_generation(runtime: &str, generation: u64) -> Result<(), String> {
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
    match kill_and_remove(runtime, &state.name) {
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

pub(crate) fn stop_if_generation(runtime: &str, generation: u64, name: &str) -> Result<(), String> {
    let matches = STATE.lock().ok().is_some_and(|guard| {
        guard
            .as_ref()
            .is_some_and(|state| state.generation == generation && state.name == name)
    });
    if matches {
        stop_generation(runtime, generation)
    } else {
        Ok(())
    }
}

fn drop_attach(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Attach to a started container. Stdin and stdout stay open for JSON-RPC.
/// A missing pipe fails closed. Stderr drains so the attach process does not stall.
pub(crate) fn attach_container_stdio(
    runtime: &str,
    name: &str,
    generation: u64,
) -> Result<(Child, ModuleStdioPipes), String> {
    if !container_name_ok(name) {
        return Err("bad container name".to_string());
    }
    let mut child = Command::new(runtime)
        .args(["attach", "--sig-proxy=false", "--", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| format!("{runtime} attach failed"))?;
    let stdin = match child.stdin.take() {
        Some(stdin) => stdin,
        None => {
            drop_attach(child);
            return Err("missing pipe".to_string());
        }
    };
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            drop_attach(child);
            return Err("missing pipe".to_string());
        }
    };
    if let Some(mut stderr) = child.stderr.take() {
        let runtime = runtime.to_string();
        let name = name.to_string();
        thread::spawn(move || {
            let mut buf = [0u8; 1024];
            let mut total = 0usize;
            loop {
                match stderr.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        total = total.saturating_add(n);
                        if total > STDERR_DRAIN_MAX {
                            if runtime == "docker" {
                                let _ = crate::docker::stop_if_generation(generation, &name);
                            } else {
                                let _ = stop_if_generation(&runtime, generation, &name);
                            }
                            break;
                        }
                    }
                }
            }
        });
    }
    Ok((child, (Box::new(stdout), Box::new(stdin))))
}

fn spawn_host_kill(runtime: String, name: String, generation: u64, kill_secs: u64) {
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
            if kill_and_remove(&runtime, &name).is_ok() {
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

fn kill_and_remove(runtime: &str, name: &str) -> Result<(), String> {
    let kill = Command::new(runtime)
        .args(["kill", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| format!("{runtime} missing"))?;
    let rm = Command::new(runtime)
        .args(["rm", "-f", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| format!("{runtime} missing"))?;
    if container_gone(runtime, name)? {
        return Ok(());
    }
    if kill.status.success() && rm.status.success() {
        return Ok(());
    }
    Err(format!("{runtime} stop failed"))
}

fn container_gone(runtime: &str, name: &str) -> Result<bool, String> {
    let output = Command::new(runtime)
        .args(["inspect", "--", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| format!("{runtime} missing"))?;
    if output.status.success() {
        return Ok(false);
    }
    if output_says_gone(&output.stdout) || output_says_gone(&output.stderr) {
        return Ok(true);
    }
    Err(format!("{runtime} inspect failed"))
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

fn confirm_local_image(runtime: &str, name: &str, digest: &str) -> Result<(), String> {
    let output = Command::new(runtime)
        .args([
            "image",
            "inspect",
            "--format",
            "{{.Digest}} {{.Id}} {{range .RepoDigests}}{{.}} {{end}}",
            "--",
            name,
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
        .any(|item| digest_matches(item, digest))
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
    pub profile: String,
    pub module: String,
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
    let profile = format!("esc{}{}", std::process::id(), seq);
    let scratch = std::path::PathBuf::from(
        meldi_core::prepare_module_scratch(&profile, "probe").expect("owned scratch"),
    );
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
            "--",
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
        profile,
        module: "probe".to_string(),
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
            .args(["image", "inspect", "--format", format, "--", image_name])
            .output()
            .expect("inspect");
        if !inspect.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&inspect.stdout);
        if let Some(item) = text.split_whitespace().find(|item| {
            crate::argv::digest_hex(item).is_some()
                || item
                    .rsplit('@')
                    .next()
                    .is_some_and(|hex| crate::argv::digest_hex(hex).is_some() || hex.len() == 64)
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
pub(crate) struct EchoFixture {
    pub runtime: String,
    pub image_name: String,
    pub digest: String,
    pub profile: String,
    pub module: String,
    pub scratch: std::path::PathBuf,
    pub work: std::path::PathBuf,
}

#[cfg(test)]
pub(crate) fn prepare_echo_fixture(runtime: &str) -> EchoFixture {
    prepare_echo_fixture_with_reply(
        runtime,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ping\"}",
    )
}

#[cfg(test)]
pub(crate) fn prepare_echo_fixture_with_reply(runtime: &str, reply: &str) -> EchoFixture {
    let seq = NAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!(
        "meldi-echo-{}-{}-{}",
        runtime,
        std::process::id(),
        seq
    ));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("rootfs/bin")).expect("rootfs");
    let profile = format!("ech{}{}", std::process::id(), seq);
    let scratch = std::path::PathBuf::from(
        meldi_core::prepare_module_scratch(&profile, "echo").expect("owned scratch"),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&scratch).expect("meta").permissions();
        perms.set_mode(0o777);
        fs::set_permissions(&scratch, perms).expect("chmod");
    }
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
    let echo = format!(
        "#!/bin/sh\n\
         IFS= read -r _line || exit 1\n\
         printf '%s\\n' '{reply}'\n"
    );
    fs::write(work.join("rootfs/echo.sh"), echo).expect("echo");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(work.join("rootfs/echo.sh"))
            .expect("echo meta")
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(work.join("rootfs/echo.sh"), perms).expect("echo chmod");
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
    let image_name = format!("meldiecho{}{}", std::process::id(), seq);
    let import = Command::new(runtime)
        .args([
            "import",
            "--change",
            "CMD [\"/bin/sh\",\"/echo.sh\"]",
            "--",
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
    EchoFixture {
        runtime: runtime.to_string(),
        image_name,
        digest,
        profile,
        module: "echo".to_string(),
        scratch,
        work,
    }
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
    use meldi_core::{
        call_stdio, plan_granted_path, start_checked, Approval, AuditPort, AuditRow,
        ContainerRuntime, LocalImage, ModuleApproval, ModuleHostError, ModuleStartPlan,
        PermissionManifest, SandboxTier,
    };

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
        ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "podman", "echo")
            .expect("plan")
    }

    #[test]
    fn podman_refuses_a_docker_plan() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        let plan = ModuleStartPlan::new(ContainerRuntime::Docker, image, false, "podman", "echo")
            .expect("plan");
        assert_eq!(
            start_runtime("podman", ContainerRuntime::Podman, &plan).expect_err("mismatch"),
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
        let err =
            start_runtime("podman", ContainerRuntime::Podman, &dummy_plan()).expect_err("missing");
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
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let mut adapter = PodmanAdapter;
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
        let _ = Command::new("podman")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
        let _ = fixture.marker;
        let _ = fixture.runtime;
        let _ = fixture.scratch;
    }

    fn echo_manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            methods: vec!["echo".to_string()],
            sandbox_backends: vec!["podman".to_string(), "docker".to_string()],
        }
    }

    fn run_echo_through_runtime(runtime: &str, adapter: &mut dyn SandboxPort) {
        let fixture = prepare_echo_fixture(runtime);
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan_runtime = if runtime == "docker" {
            ContainerRuntime::Docker
        } else {
            ContainerRuntime::Podman
        };
        let plan = ModuleStartPlan::new(
            plan_runtime,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let held = echo_manifest();
        let bound = ModuleApproval::bind(Approval::Allow, &held, &plan);
        let mut audit = MemoryAudit::new();
        let reply = call_stdio(
            &bound,
            &held,
            false,
            &plan,
            adapter,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n",
            (&mut audit, "owner"),
        )
        .expect("echo");
        assert!(reply.contains("ping"), "{reply}");
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new(runtime)
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
        let _ = fixture.runtime;
        let _ = fixture.scratch;
    }

    #[test]
    fn echo_stdio_attaches_to_a_started_container() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let podman = runtime_ready("podman");
        let docker = runtime_ready("docker");
        if !podman && !docker {
            panic!("neither runtime present; echo attach test did not run and is not a pass");
        }
        if podman {
            let mut adapter = PodmanAdapter;
            run_echo_through_runtime("podman", &mut adapter);
        }
        if docker {
            let _docker_guard = crate::docker::test_lock();
            let mut adapter = crate::docker::DockerAdapter;
            run_echo_through_runtime("docker", &mut adapter);
        }
    }

    #[test]
    fn podman_echo_stdio_attaches_when_podman_is_present() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; echo attach test did not run and is not a pass");
        }
        let mut adapter = PodmanAdapter;
        run_echo_through_runtime("podman", &mut adapter);
    }

    #[test]
    fn a_bad_container_frame_fails_closed() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; bad-frame attach test did not run and is not a pass");
        }
        let fixture = prepare_echo_fixture_with_reply("podman", "not-json");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Podman,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let mut adapter = PodmanAdapter;
        let held = echo_manifest();
        let bound = ModuleApproval::bind(Approval::Allow, &held, &plan);
        let mut audit = MemoryAudit::new();
        let err = call_stdio(
            &bound,
            &held,
            false,
            &plan,
            &mut adapter,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n",
            (&mut audit, "owner"),
        )
        .expect_err("frame");
        assert_eq!(
            err,
            ModuleHostError::Frame(meldi_core::JsonRpcError::NotObject)
        );
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("podman")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
        let _ = fixture.scratch;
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
    fn argv_fail_after_reserve_clears_podman_state() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; argv-failure test did not run and is not a pass");
        }
        clear_test_state();
        let fixture = prepare_echo_fixture("podman");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Podman,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        FORCE_BAD_ARGV.store(true, Ordering::Relaxed);
        let err = start_runtime("podman", ContainerRuntime::Podman, &plan).expect_err("argv");
        FORCE_BAD_ARGV.store(false, Ordering::Relaxed);
        assert_eq!(err, "bad container name");
        assert!(!has_running());
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("podman")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
    }

    #[test]
    fn stop_of_a_gone_podman_container_is_ok() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; gone-container test did not run and is not a pass");
        }
        clear_test_state();
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-p-already-gone".to_string(),
            generation: 11,
            attach: None,
        });
        stop_generation("podman", 11).expect("already gone");
        assert!(!has_running());
    }

    #[test]
    fn kill_and_remove_surfaces_a_missing_runtime() {
        let err = kill_and_remove("meldi-no-such-runtime", "meldi-p-x").expect_err("missing");
        assert_eq!(err, "meldi-no-such-runtime missing");
    }

    #[test]
    fn stale_podman_cleanup_does_not_stop_the_current_container() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        clear_test_state();
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-p-current".to_string(),
            generation: 9,
            attach: None,
        });
        stop_if_generation("podman", 3, "meldi-p-old").expect("stale name");
        stop_generation("podman", 3).expect("stale generation");
        assert_eq!(current_generation(), Some(9));
        stop_generation("podman", 9).expect("own generation");
        assert!(!has_running());
    }

    #[test]
    fn failed_podman_start_removes_container_after_timer_cleared_slot() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        if !runtime_ready("podman") {
            panic!("podman absent; cleanup test did not run and is not a pass");
        }
        clear_test_state();
        let fixture = prepare_echo_fixture("podman");
        let image = LocalImage::parse(&fixture.image_name, &fixture.digest).expect("image");
        let plan = ModuleStartPlan::new(
            ContainerRuntime::Podman,
            image,
            false,
            &fixture.profile,
            &fixture.module,
        )
        .expect("plan");
        let generation = start_runtime("podman", ContainerRuntime::Podman, &plan).expect("start");
        let name = STATE
            .lock()
            .expect("lock")
            .as_ref()
            .expect("state")
            .name
            .clone();
        *STATE.lock().expect("lock") = None;
        clear_reserved("podman", &name, generation).expect("cleanup");
        assert!(container_gone("podman", &name).expect("inspect"));
        *STATE.lock().expect("lock") = Some(RunState {
            name: "meldi-p-newer".to_string(),
            generation: generation.saturating_add(1),
            attach: None,
        });
        clear_reserved("podman", &name, generation).expect("stale cleanup");
        assert_eq!(current_generation(), Some(generation.saturating_add(1)));
        clear_test_state();
        let _ = fs::remove_dir_all(&fixture.work);
        let _ = Command::new("podman")
            .args(["rmi", "-f", "--", &fixture.image_name])
            .status();
    }
}
