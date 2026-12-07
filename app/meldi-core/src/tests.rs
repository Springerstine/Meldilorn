// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::hold::plan_granted_path;
use crate::port::{SandboxPort, SpyPort};
use crate::{
    Approval, Core, CoreDeny, CoreError, FileRule, HoldError, Manifest, PathHold, PathHoldPlan,
    ReadGrant, SandboxTier,
};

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

fn grant(approval: Approval, file_path: &str, host_path: &str) -> ReadGrant {
    ReadGrant {
        approval,
        file_path: file_path.to_string(),
        approved_host_file: "/var/grant/ok.txt".to_string(),
        host_path: host_path.to_string(),
    }
}

fn allowed_file() -> ReadGrant {
    grant(Approval::Allow, "/granted/ok.txt", "/var/grant/ok.txt")
}

fn apply(
    core: &Core,
    grant: &ReadGrant,
    tier: SandboxTier,
    port: &mut SpyPort,
) -> Result<PathHoldPlan, CoreError> {
    core.apply_read_to(grant, tier, port)
}

#[test]
fn owner_deny_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Deny, "/granted/ok.txt", "/var/grant/ok.txt"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("deny");
    assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn approvals_are_per_grant() {
    let core = core();
    let mut spy = SpyPort::default();
    let err = apply(
        &core,
        &grant(Approval::Deny, "/granted/ok.txt", "/var/grant/ok.txt"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("deny");
    assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
    assert_eq!(spy.apply_calls, 0);
    let plan = apply(&core, &allowed_file(), SandboxTier::Container, &mut spy).expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert!(plan.holds_granted_path_read_only());
}

#[test]
fn path_outside_manifest_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/secret/no.txt", "/var/grant/ok.txt"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("outside");
    assert!(matches!(err, CoreError::Deny(CoreDeny::NotInManifest)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_file_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(
            Approval::Allow,
            "/granted/../marker/no.txt",
            "/var/grant/ok.txt",
        ),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("dotdot");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_host_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(
            Approval::Allow,
            "/granted/ok.txt",
            "/var/grant/../other/ok.txt",
        ),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("host dotdot");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn write_false_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = core()
        .apply_write_to(Approval::Allow, "/granted/ok.txt", &mut spy)
        .expect_err("write");
    assert!(matches!(err, CoreError::Deny(CoreDeny::NotInManifest)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn host_root_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/granted/ok.txt", "/"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("root");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn same_name_file_in_another_directory_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(
            Approval::Allow,
            "/granted/ok.txt",
            "/home/owner/.ssh/ok.txt",
        ),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("same name");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn same_name_directory_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/granted/ok.txt", "/home/owner/ok.txt/"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("directory");
    assert!(matches!(err, CoreError::HostIsDirectory));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(
        &core(),
        &ReadGrant {
            approval: Approval::Allow,
            file_path: "/granted/ok.txt".to_string(),
            approved_host_file: "/home/owner/ok.txt/".to_string(),
            host_path: "/home/owner/ok.txt/".to_string(),
        },
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("approved directory");
    assert!(matches!(err, CoreError::HostIsDirectory));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn unapproved_host_path_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/granted/ok.txt", "/tmp/other.txt"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("unapproved");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/granted/ok.txt", "/home/owner/.ssh"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("ssh");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
    let err = apply(
        &core(),
        &grant(Approval::Allow, "/granted/ok.txt", "/var/grant"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("parent");
    assert!(matches!(err, CoreError::HostPathNotApproved));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn allowed_read_calls_container_once() {
    let mut spy = SpyPort::default();
    let plan = apply(&core(), &allowed_file(), SandboxTier::Container, &mut spy).expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(spy.last_hold, Some(PathHold::ReadOnly));
    assert_eq!(plan.host_file(), "/var/grant/ok.txt");
    assert_eq!(plan.guest_file(), "/granted/ok.txt");
    assert_eq!(
        plan.args(),
        &[
            "--network=none".to_string(),
            "--user".to_string(),
            "65534:65534".to_string(),
            "--read-only".to_string(),
            "--cap-drop=ALL".to_string(),
            "--security-opt=no-new-privileges".to_string(),
            "--pids-limit=32".to_string(),
            "--memory=128m".to_string(),
            "--volume".to_string(),
            "/var/grant/ok.txt:/granted/ok.txt:ro".to_string(),
        ]
    );
    assert_eq!(spy.last_args, plan.args());
    let public = core()
        .apply_read(&allowed_file(), SandboxTier::Container)
        .expect("public");
    assert_eq!(public.args(), plan.args());
}

#[test]
fn wasmtime_cli_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply(&core(), &allowed_file(), SandboxTier::WasmtimeCli, &mut spy).expect_err("cli");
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
    let plan = core()
        .apply_read(&allowed_file(), SandboxTier::Container)
        .expect("plan");
    let network: Vec<_> = plan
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
        .expect_err("writable");
    assert!(matches!(err, CoreError::WritableMountNotInThisSlice));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn adapter_error_follows_the_check() {
    struct FailPort;
    impl SandboxPort for FailPort {
        fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
            assert!(plan.holds_granted_path_read_only());
            Err("adapter refused".to_string())
        }
    }
    let err = core()
        .apply_read_to(&allowed_file(), SandboxTier::Container, &mut FailPort)
        .expect_err("adapter");
    assert!(matches!(err, CoreError::Adapter(ref text) if text == "adapter refused"));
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
    // A `.` segment is lexical. This check does not call canonicalize.
    // That check will live in the slice that opens the host file, before SandboxPort.
    assert_bad_path("/var/grant/./ok.txt");
    let err = Manifest::new(vec![FileRule {
        path: "/granted/link->secret".to_string(),
        read: true,
        write: false,
    }])
    .expect_err("arrow");
    assert_eq!(err, CoreDeny::BadPath);
}

#[test]
fn empty_manifest_is_refused() {
    let err = Manifest::new(vec![]).expect_err("empty");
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
    .expect_err("duplicate");
    assert_eq!(err, CoreDeny::DuplicatePath);
}

#[test]
fn manifest_rejects_dotdot() {
    let err = Manifest::new(vec![FileRule {
        path: "/granted/../ok.txt".to_string(),
        read: true,
        write: false,
    }])
    .expect_err("dotdot");
    assert_eq!(err, CoreDeny::BadPath);
}

#[test]
fn crate_sources_do_not_open_a_socket() {
    let sources = [
        include_str!("lib.rs"),
        include_str!("grant.rs"),
        include_str!("hold.rs"),
        include_str!("port.rs"),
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
fn lexical_miss_is_hold_bad_path() {
    let err = plan_granted_path(SandboxTier::Container, "relative", "/granted/ok.txt")
        .expect_err("relative");
    assert_eq!(err, HoldError::BadPath);
}

fn assert_bad_path(file_path: &str) {
    let mut spy = SpyPort::default();
    let err = apply(
        &core(),
        &grant(Approval::Allow, file_path, "/var/grant/ok.txt"),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("bad");
    assert!(
        matches!(err, CoreError::Deny(CoreDeny::BadPath)),
        "{file_path}: {err:?}"
    );
    assert_eq!(spy.apply_calls, 0);
}
