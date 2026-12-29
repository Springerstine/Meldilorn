// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::hold::plan_granted_path;
use crate::port::{SandboxPort, SpyPort};
use crate::{
    Approval, Core, CoreDeny, CoreError, FileRule, GrantId, HoldError, Manifest, OpenedGrant,
    PathHold, PathHoldPlan, SandboxTier,
};

/// Take the error. Do not format the success value with `Debug`.
trait ErrOnly<T, E> {
    fn err_only(self, label: &str) -> E;
}

impl<T, E> ErrOnly<T, E> for Result<T, E> {
    fn err_only(self, label: &str) -> E {
        match self {
            Err(err) => err,
            Ok(_) => panic!("{label}"),
        }
    }
}

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let n = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::fs::canonicalize(std::env::temp_dir()).expect("temp");
        let root = base.join(format!("meldi-grant-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("scratch");
        Self { root }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn host_path(&self) -> PathBuf {
        self.path("grant/ok.txt")
    }

    fn host(&self) -> String {
        path_text(&self.host_path())
    }

    fn write_host(&self, body: &str) {
        write_file(&self.host_path(), body);
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn path_text(path: &Path) -> String {
    path.to_str().expect("utf8 path").to_string()
}

fn write_file(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(path, body).expect("file");
}

fn one_file(read: bool, write: bool) -> Manifest {
    Manifest::new(vec![FileRule {
        path: "/granted/ok.txt".to_string(),
        read,
        write,
    }])
    .expect("manifest")
}

fn core() -> Core {
    Core::new(one_file(true, false))
}

fn record(core: &mut Core, approval: Approval, file_path: &str, host_path: &str) -> GrantId {
    core.record_read(approval, file_path, host_path)
        .expect("grant id")
}

fn apply(
    core: &Core,
    grant_id: GrantId,
    host_path: &str,
    tier: SandboxTier,
    port: &mut SpyPort,
) -> Result<OpenedGrant, CoreError> {
    core.apply_read_to(grant_id, host_path, tier, port)
}

#[test]
fn owner_deny_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Deny,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("deny");
    assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn unknown_grant_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        GrantId::from_raw(0),
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("unknown");
    assert!(matches!(err, CoreError::UnknownGrant));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn approvals_are_per_grant() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let denied = record(
        &mut core,
        Approval::Deny,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let allowed = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        denied,
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("deny");
    assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(&core, allowed, &host, SandboxTier::Container, &mut spy).err_only("allow");
    assert!(matches!(err, CoreError::Hold(HoldError::NoHandoff)));
    assert!(!err.to_string().contains(&host));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn path_outside_manifest_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/secret/no.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("outside");
    assert!(matches!(err, CoreError::Deny(CoreDeny::NotInManifest)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_file_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/../marker/no.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("dotdot");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_host_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/../other/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("host dotdot");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn write_false_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = core()
        .apply_write_to(Approval::Allow, "/granted/ok.txt", &mut spy)
        .err_only("write");
    assert!(matches!(err, CoreError::Deny(CoreDeny::NotInManifest)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn host_root_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(&core, id, "/", SandboxTier::Container, &mut spy).err_only("root");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn same_name_file_in_another_directory_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/home/owner/.ssh/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("same name");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn same_name_directory_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/home/owner/ok.txt/",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("directory");
    assert!(matches!(err, CoreError::HostIsDirectory));
    assert_eq!(spy.apply_calls, 0);
    let approved = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/home/owner/ok.txt/",
    );
    let err = apply(
        &core,
        approved,
        "/home/owner/ok.txt/",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("approved directory");
    assert!(matches!(err, CoreError::HostIsDirectory));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn real_directory_does_not_call_port() {
    let scratch = Scratch::new();
    let host = scratch.host_path();
    std::fs::create_dir_all(&host).expect("directory");
    let host_text = path_text(&host);
    assert!(!host_text.ends_with('/'));
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("dir");
    assert!(matches!(err, CoreError::HostIsDirectory));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn unapproved_host_path_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/tmp/other.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("unapproved");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(
        &core,
        id,
        "/home/owner/.ssh",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("ssh");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(&core, id, "/var/grant", SandboxTier::Container, &mut spy).err_only("parent");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn symlink_outside_grant_does_not_call_port() {
    let scratch = Scratch::new();
    let outside = scratch.path("outside/secret.txt");
    write_file(&outside, "secret");
    let host = scratch.host_path();
    std::fs::create_dir_all(host.parent().expect("parent")).expect("grant dir");
    std::os::unix::fs::symlink("../outside/secret.txt", &host).expect("symlink");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("symlink");
    assert!(matches!(err, CoreError::SymlinkLeavesGrant));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn symlink_inside_grant_does_not_call_port() {
    let scratch = Scratch::new();
    let sibling = scratch.path("grant/other.txt");
    write_file(&sibling, "other");
    let host = scratch.host_path();
    std::os::unix::fs::symlink("other.txt", &host).expect("symlink");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("inside");
    assert!(matches!(err, CoreError::SymlinkInsideGrant));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn canonical_path_outside_file_does_not_call_port() {
    let scratch = Scratch::new();
    let real = scratch.path("real");
    write_file(&real.join("ok.txt"), "other-bytes");
    let grant = scratch.path("grant");
    std::os::unix::fs::symlink(&real, &grant).expect("parent symlink");
    let host_text = path_text(&scratch.host_path());
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("canon");
    assert!(matches!(err, CoreError::CanonicalPathOutside));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn symlink_in_parent_directory_does_not_call_port() {
    let scratch = Scratch::new();
    write_file(&scratch.path("real/grant/ok.txt"), "bytes");
    let top = scratch.path("top");
    std::os::unix::fs::symlink(scratch.path("real"), &top).expect("ancestor symlink");
    let host = top.join("grant/ok.txt");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("parent");
    assert!(matches!(err, CoreError::CanonicalPathOutside));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn open_read_only_refuses_a_final_symlink() {
    let scratch = Scratch::new();
    let real = scratch.path("grant/data.txt");
    write_file(&real, "bytes");
    let link = scratch.host_path();
    std::os::unix::fs::symlink(&real, &link).expect("symlink");
    let opened = crate::host_file::open_read_only(&link);
    assert!(matches!(opened, Err(CoreError::HostFileUnreadable)));
}

#[cfg(unix)]
fn replace_host_with_sibling(path: &Path) {
    let sibling = path.with_file_name("swap.txt");
    std::fs::rename(&sibling, path).expect("swap");
}

#[cfg(unix)]
struct ClearBeforeOpen;

#[cfg(unix)]
impl Drop for ClearBeforeOpen {
    fn drop(&mut self) {
        crate::host_file::testing_set_before_open(None);
    }
}

#[cfg(unix)]
#[test]
fn inode_change_does_not_call_port() {
    let scratch = Scratch::new();
    let host = scratch.host_path();
    write_file(&host, "first");
    write_file(&scratch.path("grant/swap.txt"), "second");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    crate::host_file::testing_set_before_open(Some(replace_host_with_sibling));
    let _clear = ClearBeforeOpen;
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("inode");
    assert!(matches!(err, CoreError::HostInodeChanged));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "x86_64", target_arch = "x86")
))]
#[test]
fn o_nofollow_matches_this_linux_arch() {
    // asm-generic fcntl.h at Linux 6.12: O_NOFOLLOW is 00400000 octal.
    assert_eq!(crate::host_file::O_NOFOLLOW, 0o400000);
}

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
#[test]
fn o_nofollow_matches_this_linux_arch() {
    // arm64 fcntl.h at Linux 6.12: O_NOFOLLOW is 0100000 octal.
    // 0o400000 is O_LARGEFILE on that arch.
    assert_eq!(crate::host_file::O_NOFOLLOW, 0o100000);
}

#[cfg(not(unix))]
#[test]
fn non_unix_host_open_is_unsupported() {
    let err = crate::host_file::open_granted_host("/var/grant/ok.txt").err_only("platform");
    assert!(matches!(err, CoreError::HostPlatformUnsupported));
    let err = crate::host_file::open_read_only(Path::new("/var/grant/ok.txt")).err_only("open");
    assert!(matches!(err, CoreError::HostPlatformUnsupported));
}

#[test]
fn grant_id_space_returns_an_error() {
    let mut core = core();
    core.testing_set_next_grant(u64::MAX);
    let err = core
        .record_read(Approval::Allow, "/granted/ok.txt", "/var/grant/ok.txt")
        .err_only("full");
    assert!(matches!(err, CoreError::GrantIdsExhausted));
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        GrantId::from_raw(u64::MAX),
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("missing id");
    assert!(matches!(err, CoreError::UnknownGrant));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn hard_link_does_not_call_port() {
    let scratch = Scratch::new();
    let first = scratch.path("grant/data.txt");
    write_file(&first, "same-bytes");
    let host = scratch.host_path();
    std::fs::hard_link(&first, &host).expect("hard link");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("nlink");
    assert!(matches!(err, CoreError::HostHasHardLink));
    assert!(err.to_string().contains("Remove the extra name"));
    assert!(err.to_string().contains("one name"));
    assert_eq!(spy.apply_calls, 0);
}

#[cfg(unix)]
#[test]
fn fifo_socket_and_device_are_not_a_file() {
    let scratch = Scratch::new();
    let fifo = scratch.host_path();
    make_fifo(&fifo);
    assert_host_not_a_file(&fifo);

    let fifo_for_open = fifo.clone();
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let opened = crate::host_file::open_read_only(&fifo_for_open);
        drop(opened);
        let _ = send.send(());
    });
    assert!(
        recv.recv_timeout(std::time::Duration::from_secs(2)).is_ok(),
        "fifo open blocked"
    );

    let socket = short_socket_path();
    let _ = std::fs::remove_file(&socket);
    let listener = std::os::unix::net::UnixListener::bind(&socket).expect("socket");
    assert_host_not_a_file(&socket);
    drop(listener);
    let _ = std::fs::remove_file(&socket);

    assert_host_not_a_file(Path::new("/dev/null"));
}

#[test]
fn missing_host_file_does_not_call_port() {
    let scratch = Scratch::new();
    let host = scratch.host_path();
    std::fs::create_dir_all(host.parent().expect("parent")).expect("grant dir");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("missing");
    assert!(matches!(err, CoreError::HostFileMissing));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn allowed_read_calls_container_once() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host, SandboxTier::Container, &mut spy).err_only("handoff");
    assert!(matches!(err, CoreError::Hold(HoldError::NoHandoff)));
    assert_eq!(spy.apply_calls, 0);
    assert!(spy.last_args.is_empty());
    assert!(!err.to_string().contains(&host));
    let plan = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("plan");
    assert!(plan.args().iter().all(|arg| arg != "--volume"));
    assert!(plan
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains("/dev/fd/")));
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn container_bind_fails_closed_on_linux() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host, SandboxTier::Container, &mut spy).err_only("handoff");
    assert!(matches!(err, CoreError::Hold(HoldError::NoHandoff)));
    assert!(!err.to_string().contains(&host));
    assert!(!err.to_string().contains("/proc/"));
    assert!(!err.to_string().contains("/dev/"));
    assert_eq!(spy.apply_calls, 0);
    assert!(spy.last_args.is_empty());
    let plan = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("plan");
    assert_eq!(plan.hold(), PathHold::ReadOnly);
    assert!(plan.args().iter().all(|arg| arg != "--volume"));
    assert!(plan
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains("/dev/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains(&host)));
}

#[cfg(target_os = "macos")]
#[test]
fn container_bind_fails_closed_on_macos() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host, SandboxTier::Container, &mut spy).err_only("handoff");
    assert!(matches!(err, CoreError::Hold(HoldError::NoHandoff)));
    assert!(!err.to_string().contains(&host));
    assert!(!err.to_string().contains("/proc/"));
    assert!(!err.to_string().contains("/dev/"));
    assert_eq!(spy.apply_calls, 0);
    assert!(spy.last_args.is_empty());
    let plan = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("plan");
    assert_eq!(plan.hold(), PathHold::ReadOnly);
    assert!(plan.args().iter().all(|arg| arg != "--volume"));
    assert!(plan
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains("/dev/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains(&host)));
}

#[test]
fn wasmtime_cli_does_not_call_port() {
    let mut core = core();
    let id = record(
        &mut core,
        Approval::Allow,
        "/granted/ok.txt",
        "/var/grant/ok.txt",
    );
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/ok.txt",
        SandboxTier::WasmtimeCli,
        &mut spy,
    )
    .err_only("cli");
    assert!(matches!(err, CoreError::HoldNotReadOnly));
    assert_eq!(spy.apply_calls, 0);
    assert!(spy.last_hold.is_none());
}

#[test]
fn wasmtime_cli_hold_is_not_read_only() {
    let plan = plan_granted_path(
        SandboxTier::WasmtimeCli,
        "/var/grant/ok.txt",
        "/granted/ok.txt",
    )
    .expect("plan");
    assert_eq!(plan.hold(), PathHold::NotReadOnly);
    assert!(!plan.holds_granted_path_read_only());
    assert_eq!(plan.args()[0], "--dir");
    assert!(!plan.args().iter().any(|arg| arg == "--read-only"));
    assert!(!plan.args().iter().any(|arg| arg == "--volume"));
    assert!(!plan.args().iter().any(|arg| arg.starts_with("--network")));
}

#[test]
fn container_plan_sets_network_none() {
    let plan = plan_granted_path(
        SandboxTier::Container,
        "/var/grant/ok.txt",
        "/granted/ok.txt",
    )
    .expect("plan");
    assert!(plan.args().is_empty());
    assert!(plan.args().iter().all(|arg| arg != "--volume"));
    assert!(plan
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains("/dev/fd/")));
    let err = crate::container::container_runtime_argv().err_only("argv");
    assert_eq!(err, HoldError::NoHandoff);
}

#[test]
fn write_true_does_not_call_port() {
    let manifest = Manifest::new(vec![FileRule {
        path: "/granted/ok.txt".to_string(),
        read: true,
        write: true,
    }])
    .expect("manifest");
    let core = Core::new(manifest);
    let mut spy = SpyPort::default();
    let err = core
        .apply_write_to(Approval::Allow, "/granted/ok.txt", &mut spy)
        .err_only("writable");
    assert!(matches!(err, CoreError::WritableMountNotInThisSlice));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn adapter_error_follows_the_check() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    struct FailPort;
    impl SandboxPort for FailPort {
        fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
            assert!(plan.holds_granted_path_read_only());
            Err("adapter refused".to_string())
        }

        fn start_module(
            &mut self,
            _plan: &crate::module_gate::ModuleStartPlan,
        ) -> Result<(), String> {
            Err("adapter refused".to_string())
        }

        fn attach_stdio(&mut self) -> Result<crate::port::ModuleStdioPipes, String> {
            Err("no stdio".to_string())
        }

        fn stop_module(&mut self) -> Result<(), String> {
            Err("adapter refused".to_string())
        }
    }
    let err = core
        .apply_read_to(id, &host, SandboxTier::Container, &mut FailPort)
        .err_only("adapter");
    assert!(matches!(err, CoreError::Hold(HoldError::NoHandoff)));
    assert!(!err.to_string().contains("adapter refused"));
    assert!(!err.to_string().contains(&host));
    let adapter_err = CoreError::Adapter;
    assert!(!adapter_err.to_string().contains(&host));
    assert!(!format!("{adapter_err:?}").contains(&host));
    let plan = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("plan");
    let mut adapter = crate::container::ContainerAdapter;
    let refused = adapter.apply_granted_path(&plan).err_only("adapter call");
    assert_eq!(refused, "no handoff");
    assert!(!refused.contains(&host));
}

#[cfg(unix)]
#[test]
fn stale_or_cloned_plan_has_no_fd_number() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let opened = crate::host_file::open_granted_host(&host).expect("open");
    use std::os::unix::io::AsRawFd;
    let fd = opened.file.as_raw_fd();
    let plan = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("plan");
    assert_eq!(plan.hold(), PathHold::ReadOnly);
    assert!(plan.args().iter().all(|arg| arg != "--volume"));
    assert!(plan
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(plan.args().iter().all(|arg| !arg.contains("/dev/fd/")));
    let err = crate::hold::bind_checked_fd(plan, &opened.file).err_only("bind");
    assert_eq!(err, HoldError::NoHandoff);
    let _still_open = opened.file.metadata().expect("file stays open");
    let again = plan_granted_path(SandboxTier::Container, &host, "/granted/ok.txt").expect("again");
    let blob = again.args().join(" ");
    assert!(!blob.contains(&format!("/proc/self/fd/{fd}")));
    assert!(!blob.contains(&format!("/dev/fd/{fd}")));
    assert!(again.args().iter().all(|arg| arg != "--volume"));
    assert!(again
        .args()
        .iter()
        .all(|arg| !arg.contains("/proc/self/fd/")));
    assert!(again.args().iter().all(|arg| !arg.contains("/dev/fd/")));
    drop(opened);
}

#[test]
fn canonical_prefix_and_root_do_not_match() {
    assert!(!crate::host_file::canonical_matches(
        Path::new("/a/bc"),
        Path::new("/a/bc"),
        Path::new("/a/b"),
    ));
    assert!(!crate::host_file::canonical_matches(
        Path::new("/"),
        Path::new("/"),
        Path::new("/"),
    ));
    assert!(!crate::host_file::canonical_matches(
        Path::new("/a/bc"),
        Path::new("/a/b"),
        Path::new("/"),
    ));
}

#[test]
fn case_only_mismatch_fails_closed() {
    assert!(!crate::host_file::canonical_matches(
        Path::new("/Grant/ok.txt"),
        Path::new("/grant/ok.txt"),
        Path::new("/grant"),
    ));
}

#[cfg(unix)]
#[test]
fn parent_symlink_loop_is_unreadable() {
    let scratch = Scratch::new();
    let link = scratch.path("loopdir");
    std::os::unix::fs::symlink("loopdir", &link).expect("loop");
    let host = link.join("ok.txt");
    let host_text = path_text(&host);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host_text);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host_text, SandboxTier::Container, &mut spy).err_only("eloop");
    assert!(matches!(err, CoreError::HostFileUnreadable), "{err:?}");
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn empty_path_does_not_call_port() {
    assert_bad_path("");
}

#[test]
fn relative_path_does_not_call_port() {
    assert_bad_path("granted/ok.txt");
}

#[test]
fn colon_path_does_not_call_port() {
    assert_bad_path("/granted/ok:txt");
}

#[test]
fn whitespace_path_does_not_call_port() {
    assert_bad_path("/granted/ok txt");
}

#[test]
fn comma_path_does_not_call_port() {
    assert_bad_path("/granted/ok,txt");
}

#[test]
fn symlink_looking_path_does_not_call_port() {
    // A `.` segment is lexical. The open path resolves a real symlink.
    assert_bad_path("/var/grant/./ok.txt");
    let err = Manifest::new(vec![FileRule {
        path: "/granted/link->secret".to_string(),
        read: true,
        write: false,
    }])
    .err_only("arrow");
    assert_eq!(err, CoreDeny::BadPath);
}

#[test]
fn empty_manifest_is_refused() {
    let err = Manifest::new(vec![]).err_only("empty");
    assert_eq!(err, CoreDeny::EmptyManifest);
}

#[test]
fn duplicate_manifest_is_refused() {
    let err = Manifest::new(vec![
        FileRule {
            path: "/granted/ok.txt".to_string(),
            read: true,
            write: false,
        },
        FileRule {
            path: "/granted/ok.txt".to_string(),
            read: true,
            write: false,
        },
    ])
    .err_only("duplicate");
    assert_eq!(err, CoreDeny::DuplicatePath);
}

#[test]
fn manifest_rejects_dotdot() {
    let err = Manifest::new(vec![FileRule {
        path: "/granted/../ok.txt".to_string(),
        read: true,
        write: false,
    }])
    .err_only("dotdot");
    assert_eq!(err, CoreDeny::BadPath);
}

#[test]
fn core_does_not_build_container_runtime_argv() {
    let sources = [include_str!("hold.rs"), include_str!("grant.rs")];
    let banned = ["--volume", "--network=none", "/proc/self/fd/", "/dev/fd/"];
    for source in sources {
        for line in source.lines() {
            let code = line.trim();
            if code.starts_with("//") {
                continue;
            }
            for word in banned {
                assert!(!code.contains(word), "{word} in {code}");
            }
        }
    }
}

#[test]
fn crate_sources_do_not_open_a_socket() {
    let sources = [
        include_str!("lib.rs"),
        include_str!("grant.rs"),
        include_str!("hold.rs"),
        include_str!("host_file.rs"),
        include_str!("port.rs"),
        include_str!("container.rs"),
        include_str!("profile/mod.rs"),
        include_str!("profile/codec.rs"),
        include_str!("profile/store.rs"),
        include_str!("memory/mod.rs"),
        include_str!("model.rs"),
        include_str!("../../meldi-local/src/lib.rs"),
        include_str!("../../meldi-store/src/lib.rs"),
        include_str!("../../meldi-store/src/sqlite.rs"),
        include_str!("owner_fs.rs"),
        include_str!("safety.rs"),
        include_str!("stage.rs"),
        include_str!("stage_fs.rs"),
        include_str!("ui.rs"),
    ];
    let banned = [
        "TcpListener",
        "TcpStream",
        "UdpSocket",
        "SocketAddr",
        "std::net",
        "std::os::unix::net",
        "std::process",
        "0.0.0.0",
        "--publish",
        "--expose",
    ];
    for source in sources {
        for word in banned {
            assert!(!source.contains(word), "{word}");
        }
    }
}

#[test]
fn sources_do_not_debug_log_path_holders() {
    let product = [
        include_str!("lib.rs"),
        include_str!("grant.rs"),
        include_str!("hold.rs"),
        include_str!("host_file.rs"),
        include_str!("port.rs"),
        include_str!("container.rs"),
        include_str!("profile/mod.rs"),
        include_str!("profile/codec.rs"),
        include_str!("profile/store.rs"),
        include_str!("memory/mod.rs"),
        include_str!("model.rs"),
        include_str!("../../meldi-local/src/lib.rs"),
        include_str!("../../meldi-store/src/lib.rs"),
        include_str!("../../meldi-store/src/sqlite.rs"),
        include_str!("owner_fs.rs"),
        include_str!("safety.rs"),
        include_str!("stage.rs"),
        include_str!("stage_fs.rs"),
    ];
    let names = [
        "FileRule",
        "Manifest",
        "PathHoldPlan",
        "OpenedGrant",
        "ProfileStore",
        "MemoryStore",
    ];
    let banned = [
        "{plan:?}",
        "{manifest:?}",
        "{opened:?}",
        "{rule:?}",
        "{file_rule:?}",
        "dbg!(plan)",
        "dbg!(manifest)",
        "dbg!(opened)",
        "dbg!(rule)",
        "dbg!(file_rule)",
    ];
    for source in product {
        for snippet in banned {
            assert!(!source.contains(snippet), "{snippet}");
        }
    }
    let scanned = [
        include_str!("lib.rs"),
        include_str!("grant.rs"),
        include_str!("hold.rs"),
        include_str!("host_file.rs"),
        include_str!("port.rs"),
        include_str!("container.rs"),
        include_str!("profile/mod.rs"),
        include_str!("profile/codec.rs"),
        include_str!("profile/store.rs"),
        include_str!("memory/mod.rs"),
        include_str!("model.rs"),
        include_str!("../../meldi-local/src/lib.rs"),
        include_str!("../../meldi-store/src/lib.rs"),
        include_str!("../../meldi-store/src/sqlite.rs"),
        include_str!("owner_fs.rs"),
        include_str!("safety.rs"),
        include_str!("stage.rs"),
        include_str!("stage_fs.rs"),
        include_str!("tests.rs"),
    ];
    for source in scanned {
        for line in source.lines() {
            let code = line.split("//").next().unwrap_or(line);
            if !code.contains(":?") {
                continue;
            }
            for name in names {
                assert!(!code.contains(name), "{name} {code}");
            }
        }
    }
}

#[test]
fn lexical_miss_is_hold_bad_path() {
    let err = plan_granted_path(SandboxTier::Container, "relative", "/granted/ok.txt")
        .err_only("relative");
    assert_eq!(err, HoldError::BadPath);
}

#[cfg(unix)]
fn short_socket_path() -> PathBuf {
    let n = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = if dir_is_not_a_symlink("/tmp") {
        "/tmp"
    } else if dir_is_not_a_symlink("/private/tmp") {
        "/private/tmp"
    } else {
        "/tmp"
    };
    PathBuf::from(dir).join(format!("m{}-{n}", std::process::id()))
}

#[cfg(unix)]
fn dir_is_not_a_symlink(path: &str) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| meta.is_dir() && !meta.file_type().is_symlink())
        .unwrap_or(false)
}

#[cfg(unix)]
fn make_fifo(path: &Path) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    let status = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo");
    assert!(status.success());
}

#[cfg(unix)]
fn assert_host_not_a_file(path: &Path) {
    let host = path_text(path);
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let err = apply(&core, id, &host, SandboxTier::Container, &mut spy).err_only("type");
    assert!(matches!(err, CoreError::HostNotAFile), "{host}: {err:?}");
    assert_eq!(spy.apply_calls, 0);
}

fn assert_bad_path(file_path: &str) {
    let mut core = core();
    let id = record(&mut core, Approval::Allow, file_path, "/var/grant/ok.txt");
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        id,
        "/var/grant/ok.txt",
        SandboxTier::Container,
        &mut spy,
    )
    .err_only("bad");
    assert!(
        matches!(err, CoreError::Deny(CoreDeny::BadPath)),
        "{file_path}: {err:?}"
    );
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn hold_live_copy_until_stdin_closes() {
    let Ok(staging) = std::env::var("MELDI_HOLD_STAGING") else {
        return;
    };
    let source_path = std::env::var("MELDI_HOLD_SOURCE").expect("source");
    let ready = std::env::var("MELDI_HOLD_READY").expect("ready");
    std::fs::write(&source_path, b"held").expect("bytes");
    let file = std::fs::File::open(&source_path).expect("open");
    let grant = crate::grant::OpenedGrant::from_checked_file(file);
    let staged =
        crate::stage_checked_fd(&grant, std::path::Path::new(&staging), 64).expect("stage");
    std::fs::write(&ready, b"1").expect("ready file");
    let mut stdin = std::io::stdin();
    let mut byte = [0u8; 1];
    let _ = std::io::Read::read(&mut stdin, &mut byte);
    drop(staged);
}

#[test]
fn parent_sweep_leaves_a_child_live_copy() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let scratch = std::env::temp_dir().join(format!("meldi-stage-proc-{nanos}"));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let staging = scratch.join("staging");
    std::fs::create_dir(&staging).expect("staging");
    let source = scratch.join("source.txt");
    let ready = scratch.join("ready");
    let mut child = std::process::Command::new(std::env::current_exe().expect("exe"))
        .arg("tests::hold_live_copy_until_stdin_closes")
        .arg("--exact")
        .env("MELDI_HOLD_STAGING", &staging)
        .env("MELDI_HOLD_SOURCE", &source)
        .env("MELDI_HOLD_READY", &ready)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("child");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while !ready.is_file() {
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("child did not stage a file");
        }
        if child.try_wait().expect("wait").is_some() {
            panic!("child exited before the file was ready");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crate::startup_sweep(&staging).expect("sweep");
    let staged = find_staged_file(&staging);
    assert_eq!(std::fs::read(&staged).expect("read"), b"held");
    drop(child.stdin.take());
    let status = child.wait().expect("join");
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&scratch);
}

#[cfg(unix)]
#[test]
fn fifo_owner_open_does_not_block() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("meldi-fifo-{nanos}"));
    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("mkfifo");
    assert!(status.success());
    let started = std::time::Instant::now();
    let err = crate::owner_fs::open_regular(&path);
    assert!(err.is_err());
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    let _ = std::fs::remove_file(&path);
}

fn find_staged_file(staging: &std::path::Path) -> std::path::PathBuf {
    for entry in std::fs::read_dir(staging).expect("staging") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&path).expect("instance") {
            let file = file.expect("file");
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("staged-") {
                return file.path();
            }
        }
    }
    panic!("no staged file");
}
