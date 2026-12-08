// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{Read, Write};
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

fn container_args(checked_fd: &str) -> Vec<String> {
    vec![
        "--network=none".to_string(),
        "--user".to_string(),
        "65534:65534".to_string(),
        "--read-only".to_string(),
        "--cap-drop=ALL".to_string(),
        "--security-opt=no-new-privileges".to_string(),
        "--pids-limit=32".to_string(),
        "--memory=128m".to_string(),
        "--volume".to_string(),
        format!("{checked_fd}:/granted/ok.txt:ro"),
    ]
}

fn assert_checked_fd_volume(args: &[String], host: &str) {
    let source = crate::hold::volume_source(args).expect("volume source");
    assert!(crate::hold::is_checked_fd_path(source), "{source}");
    assert!(!source.contains(host));
    assert_eq!(args, container_args(source).as_slice());
    let volume = args.last().expect("volume");
    assert_ne!(volume, &format!("{host}:/granted/ok.txt:ro"));
    assert!(!volume.contains(host));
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
    let opened = apply(&core, allowed, &host, SandboxTier::Container, &mut spy).expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert!(opened.plan().holds_granted_path_read_only());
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
    let mut opened = apply(&core, id, &host, SandboxTier::Container, &mut spy).expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(spy.last_hold, Some(PathHold::ReadOnly));
    assert_eq!(opened.plan().host_file(), host);
    assert_eq!(opened.plan().guest_file(), "/granted/ok.txt");
    assert_checked_fd_volume(opened.plan().args(), &host);
    assert!(opened
        .plan()
        .args()
        .iter()
        .all(|arg| !arg.contains("seccomp")));
    assert_eq!(spy.last_args, opened.plan().args());
    let mut body = String::new();
    opened
        .file_mut()
        .read_to_string(&mut body)
        .expect("read granted file");
    assert_eq!(body, "granted-bytes");
    assert!(opened.file_mut().write(b"x").is_err());
    let mut public = core
        .apply_read(id, &host, SandboxTier::Container)
        .expect("public");
    assert_checked_fd_volume(public.plan().args(), &host);
    let opened_flags = &opened.plan().args()[..opened.plan().args().len() - 1];
    let public_flags = &public.plan().args()[..public.plan().args().len() - 1];
    assert_eq!(opened_flags, public_flags);
    body.clear();
    public
        .file_mut()
        .read_to_string(&mut body)
        .expect("read again");
    assert_eq!(body, "granted-bytes");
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
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let opened = core
        .apply_read(id, &host, SandboxTier::Container)
        .expect("plan");
    let network: Vec<_> = opened
        .plan()
        .args()
        .iter()
        .filter(|arg| {
            arg == &"-p"
                || arg == &"--publish"
                || arg.starts_with("--publish=")
                || arg.starts_with("--network")
                || arg.contains("0.0.0.0")
        })
        .cloned()
        .collect();
    assert_eq!(network, vec!["--network=none".to_string()]);
    assert!(opened
        .plan()
        .args()
        .iter()
        .all(|arg| !arg.contains("seccomp")));
    assert!(opened.plan().args().iter().all(|arg| !arg.contains(&host)));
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
    }
    let err = core
        .apply_read_to(id, &host, SandboxTier::Container, &mut FailPort)
        .err_only("adapter");
    assert!(matches!(err, CoreError::Adapter));
    let shown = err.to_string();
    assert!(!shown.contains("adapter refused"));
    assert!(!shown.contains(&host));
    let debug = format!("{err:?}");
    assert!(!debug.contains("adapter refused"));
    assert!(!debug.contains(&host));
}

#[test]
fn container_volume_uses_checked_fd() {
    let scratch = Scratch::new();
    scratch.write_host("granted-bytes");
    let host = scratch.host();
    let mut core = core();
    let id = record(&mut core, Approval::Allow, "/granted/ok.txt", &host);
    let mut spy = SpyPort::default();
    let opened = apply(&core, id, &host, SandboxTier::Container, &mut spy).expect("fd");
    assert_eq!(spy.apply_calls, 1);
    assert_checked_fd_volume(opened.plan().args(), &host);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let source = crate::hold::volume_source(opened.plan().args()).expect("source");
        let via_fd = std::fs::metadata(source).expect("fd path");
        let via_file = opened.file().metadata().expect("open file");
        assert_eq!(via_fd.dev(), via_file.dev());
        assert_eq!(via_fd.ino(), via_file.ino());
    }
}

#[test]
fn unbound_container_plan_omits_the_host_path() {
    let host = "/var/grant/ok.txt";
    let plan = plan_granted_path(SandboxTier::Container, host, "/granted/ok.txt").expect("plan");
    assert_eq!(plan.hold(), PathHold::ReadOnly);
    assert!(plan.args().iter().all(|arg| !arg.contains(host)));
    assert!(crate::hold::volume_source(plan.args()).is_none());
    assert!(!crate::hold::is_checked_fd_path(host));
    assert!(crate::hold::is_checked_fd_path("/proc/self/fd/4"));
    assert!(crate::hold::is_checked_fd_path("/dev/fd/4"));
    assert!(!crate::hold::is_checked_fd_path("/proc/self/fd/"));
    assert!(!crate::hold::is_checked_fd_path("/proc/self/fd/4/extra"));
    assert!(!crate::hold::is_checked_fd_path("/a/b"));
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
fn crate_sources_do_not_open_a_socket() {
    let sources = [
        include_str!("lib.rs"),
        include_str!("grant.rs"),
        include_str!("hold.rs"),
        include_str!("host_file.rs"),
        include_str!("port.rs"),
        include_str!("container.rs"),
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
    ];
    let names = ["FileRule", "Manifest", "PathHoldPlan", "OpenedGrant"];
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
