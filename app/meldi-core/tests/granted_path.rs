// SPDX-License-Identifier: Apache-2.0 OR MIT

use meldi_core::{
    plan_granted_path, Approval, Core, CoreDeny, CoreError, FileRule, GrantedPath, Manifest,
    PathHold, SandboxPort, SandboxTier, SpyPort,
};

fn read_only_manifest() -> Manifest {
    Manifest::new(vec![FileRule {
        path: "/granted/ok.txt".to_string(),
        read: true,
        write: false,
    }])
    .expect("manifest")
}

fn core(approval: Approval) -> Core {
    Core::new(read_only_manifest(), approval)
}

fn granted() -> GrantedPath {
    GrantedPath {
        host_dir: "/var/grant".to_string(),
        guest_dir: "/granted".to_string(),
    }
}

fn apply_read(
    core: &Core,
    file_path: &str,
    granted: &GrantedPath,
    tier: SandboxTier,
    port: &mut SpyPort,
) -> Result<meldi_core::PathHoldPlan, CoreError> {
    core.apply_read(file_path, granted, tier, port)
}

#[test]
fn owner_deny_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply_read(
        &core(Approval::Deny),
        "/granted/ok.txt",
        &granted(),
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("deny");
    assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
    assert_eq!(spy.apply_calls, 0);
    assert!(spy.last_hold.is_none());
}

#[test]
fn path_outside_manifest_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply_read(
        &core(Approval::Allow),
        "/secret/no.txt",
        &GrantedPath {
            host_dir: "/var/secret".to_string(),
            guest_dir: "/secret".to_string(),
        },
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
    let err = apply_read(
        &core(Approval::Allow),
        "/granted/../marker/no.txt",
        &granted(),
        SandboxTier::WasmtimeCli,
        &mut spy,
    )
    .expect_err("dotdot");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_host_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &GrantedPath {
            host_dir: "/var/grant/../other".to_string(),
            guest_dir: "/granted".to_string(),
        },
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
    let err = core(Approval::Allow)
        .apply_write("/granted/ok.txt", &mut spy)
        .expect_err("write");
    assert!(matches!(err, CoreError::Deny(CoreDeny::NotInManifest)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn file_outside_guest_dir_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &GrantedPath {
            host_dir: "/var/grant".to_string(),
            guest_dir: "/other".to_string(),
        },
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("guest");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn host_root_does_not_call_port() {
    let mut spy = SpyPort::default();
    let err = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &GrantedPath {
            host_dir: "/".to_string(),
            guest_dir: "/granted".to_string(),
        },
        SandboxTier::Container,
        &mut spy,
    )
    .expect_err("root");
    assert!(matches!(err, CoreError::Deny(CoreDeny::BadPath)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn allowed_read_calls_container_once() {
    let mut spy = SpyPort::default();
    let plan = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &granted(),
        SandboxTier::Container,
        &mut spy,
    )
    .expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(spy.last_hold, Some(PathHold::ReadOnly));
    assert!(plan.holds_granted_path_read_only());
    assert_eq!(plan.tier(), SandboxTier::Container);
    assert_eq!(
        plan.args(),
        &[
            "--read-only".to_string(),
            "--volume".to_string(),
            "/var/grant:/granted:ro".to_string(),
        ]
    );
    assert_eq!(spy.last_args, plan.args());
}

#[test]
fn allowed_read_calls_wasmtime_cli_once() {
    let mut spy = SpyPort::default();
    let plan = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &granted(),
        SandboxTier::WasmtimeCli,
        &mut spy,
    )
    .expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(spy.last_hold, Some(PathHold::NotReadOnly));
    assert!(!plan.holds_granted_path_read_only());
    assert_eq!(plan.hold(), PathHold::NotReadOnly);
    assert_eq!(
        plan.args(),
        &["--dir".to_string(), "/var/grant::/granted".to_string(),]
    );
    assert_eq!(spy.last_args, plan.args());
}

#[test]
fn container_plan_holds_the_path_read_only() {
    let plan = plan_granted_path(SandboxTier::Container, &granted()).expect("plan");
    assert_eq!(plan.hold(), PathHold::ReadOnly);
    assert!(plan.holds_granted_path_read_only());
    let spec = plan
        .args()
        .iter()
        .position(|arg| arg == "--volume")
        .map(|index| plan.args()[index + 1].as_str())
        .expect("volume");
    assert_eq!(spec, "/var/grant:/granted:ro");
    assert_eq!(
        spec.split(':').collect::<Vec<_>>(),
        vec!["/var/grant", "/granted", "ro"]
    );
    assert!(plan.args().iter().any(|arg| arg == "--read-only"));
    assert!(!plan.args().iter().any(|arg| arg.contains(":rw")));
}

#[test]
fn wasmtime_cli_plan_records_not_read_only() {
    let plan = plan_granted_path(SandboxTier::WasmtimeCli, &granted()).expect("plan");
    assert_eq!(plan.hold(), PathHold::NotReadOnly);
    assert!(!plan.holds_granted_path_read_only());
    assert_eq!(plan.args()[0], "--dir");
    assert_eq!(plan.args()[1], "/var/grant::/granted");
    assert!(!plan.args().iter().any(|arg| arg == "--read-only"));
    assert!(!plan.args().iter().any(|arg| arg.contains(":ro")));
    assert!(!plan.args().iter().any(|arg| arg == "--volume"));
}

#[test]
fn plans_omit_publish_and_network() {
    for tier in [SandboxTier::Container, SandboxTier::WasmtimeCli] {
        let plan = plan_granted_path(tier, &granted()).expect("plan");
        assert!(!exposes_network(plan.args()), "{tier:?}");
    }
}

#[test]
fn write_true_does_not_call_port() {
    let manifest = Manifest::new(vec![FileRule {
        path: "/granted/ok.txt".to_string(),
        read: true,
        write: true,
    }])
    .expect("manifest");
    let core = Core::new(manifest, Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply_write("/granted/ok.txt", &mut spy)
        .expect_err("writable");
    assert!(matches!(err, CoreError::WritableMountNotInThisSlice));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn adapter_error_follows_the_check() {
    struct FailPort;
    impl SandboxPort for FailPort {
        fn apply_granted_path(&mut self, plan: &meldi_core::PathHoldPlan) -> Result<(), String> {
            assert!(plan.holds_granted_path_read_only());
            Err("adapter refused".to_string())
        }
    }
    let err = core(Approval::Allow)
        .apply_read(
            "/granted/ok.txt",
            &granted(),
            SandboxTier::Container,
            &mut FailPort,
        )
        .expect_err("adapter");
    assert!(matches!(err, CoreError::Adapter(ref text) if text == "adapter refused"));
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
fn trailing_slash_uses_the_normalized_path() {
    let mut spy = SpyPort::default();
    let plan = apply_read(
        &core(Approval::Allow),
        "/granted/ok.txt",
        &GrantedPath {
            host_dir: "/var/grant/".to_string(),
            guest_dir: "/granted/".to_string(),
        },
        SandboxTier::Container,
        &mut spy,
    )
    .expect("slash");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(plan.host_dir(), "/var/grant");
    assert_eq!(plan.guest_dir(), "/granted");
    assert_eq!(plan.args()[2], "/var/grant:/granted:ro");
}

#[test]
fn crate_sources_do_not_open_a_socket() {
    let sources = [
        include_str!("../src/lib.rs"),
        include_str!("../src/grant.rs"),
        include_str!("../src/hold.rs"),
        include_str!("../src/port.rs"),
    ];
    let banned = [
        "TcpListener",
        "UdpSocket",
        "std::net",
        "std::process",
        "0.0.0.0",
        "--publish",
    ];
    for source in sources {
        for word in banned {
            assert!(!source.contains(word), "{word}");
        }
    }
}

fn exposes_network(args: &[String]) -> bool {
    args.iter().any(|arg| {
        arg == "-p"
            || arg == "--publish"
            || arg.starts_with("--publish=")
            || arg.starts_with("--network")
            || arg.contains("0.0.0.0")
            || arg.contains("--listen")
    })
}
