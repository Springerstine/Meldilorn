// SPDX-License-Identifier: Apache-2.0 OR MIT

use spike_s3_sandbox::{
    container_argv, fixture_manifest, probe_request, wasmtime_argv, Approval, Core, CoreError,
    Grant, SpyPort,
};
use std::path::Path;

#[test]
fn owner_deny_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Deny);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::ReadFile {
                path: "/granted/ok.txt".to_string(),
            },
            &mut spy,
        )
        .expect_err("deny");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
    let err = core.start(&mut spy).expect_err("deny start");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.start_calls, 0);
}

#[test]
fn path_outside_manifest_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::ReadFile {
                path: "/secret/no.txt".to_string(),
            },
            &mut spy,
        )
        .expect_err("outside");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn dotdot_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::ReadFile {
                path: "/granted/../marker/no.txt".to_string(),
            },
            &mut spy,
        )
        .expect_err("dotdot");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn network_none_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::Network {
                host: "example.test".to_string(),
            },
            &mut spy,
        )
        .expect_err("network");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn shell_false_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core.apply(&Grant::Shell, &mut spy).expect_err("shell");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn unknown_secret_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::Secret {
                name: "example-token".to_string(),
            },
            &mut spy,
        )
        .expect_err("secret");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn write_false_does_not_call_adapter() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    let err = core
        .apply(
            &Grant::WriteFile {
                path: "/granted/ok.txt".to_string(),
            },
            &mut spy,
        )
        .expect_err("write");
    assert!(matches!(err, CoreError::Deny(_)));
    assert_eq!(spy.apply_calls, 0);
}

#[test]
fn allowed_read_calls_adapter_once() {
    let core = Core::new(fixture_manifest(), Approval::Allow);
    let mut spy = SpyPort::default();
    core.apply(
        &Grant::ReadFile {
            path: "/granted/ok.txt".to_string(),
        },
        &mut spy,
    )
    .expect("allow");
    assert_eq!(spy.apply_calls, 1);
    assert_eq!(spy.start_calls, 0);
}

#[test]
fn allowed_manifest_starts_once() {
    let manifest = fixture_manifest();
    assert_eq!(manifest.backends, vec!["wasmtime", "podman", "docker"]);
    let core = Core::new(manifest, Approval::Allow);
    let mut spy = SpyPort::default();
    let report = core.start(&mut spy).expect("start");
    assert_eq!(spy.start_calls, 1);
    assert_eq!(spy.apply_calls, 0);
    assert!(!report.pass);
}

#[test]
fn wasmtime_argv_denies_network_and_has_no_listen() {
    let args = wasmtime_argv(
        Path::new("wasmtime"),
        Path::new("guest.wasm"),
        Path::new("/tmp/grant"),
    );
    assert!(args.iter().any(|arg| arg == "inherit-network=n"));
    assert!(args.iter().any(|arg| arg == "tcp=n"));
    assert!(args.iter().any(|arg| arg == "udp=n"));
    assert!(!args.iter().any(|arg| arg.contains("gdbstub")));
    assert!(!args.iter().any(|arg| arg.contains("tcplisten")));
    assert!(!args.iter().any(|arg| arg.contains("readonly")));
    assert!(!args.iter().any(|arg| arg.contains("read-only")));
    spike_s3_sandbox::vet_no_listen(&args).expect("vet");
}

#[test]
fn container_argv_has_no_publish_and_uses_network_none() {
    let grant = Path::new("/tmp/meldilorn-s3-grant");
    for (runtime, docker) in [("podman", false), ("docker", true)] {
        let image = if docker {
            "meldilorn-s3-spike:p1"
        } else {
            "/tmp/meldilorn-s3-rootfs"
        };
        let args = container_argv(
            runtime,
            image,
            grant,
            Some(Path::new("/tmp/s3-seccomp.json")),
            docker,
        );
        assert!(args.iter().any(|arg| arg == "--network=none"));
        assert!(args.iter().any(|arg| arg == "--user"));
        assert!(args
            .iter()
            .any(|arg| arg == spike_s3_sandbox::CONTAINER_USER));
        assert!(args.iter().any(|arg| arg == "--read-only"));
        assert!(args.iter().any(|arg| arg.contains("seccomp=")));
        assert!(!args.iter().any(|arg| arg == "-p" || arg == "--publish"));
        assert!(!args.iter().any(|arg| arg.contains("marker")));
        spike_s3_sandbox::vet_no_listen(&args).expect("vet");
        let open = container_argv(runtime, image, grant, None, docker);
        assert!(open.iter().any(|arg| arg == "--network=none"));
        assert!(open.iter().any(|arg| arg == "--user"));
        assert!(!open.iter().any(|arg| arg.contains("seccomp=")));
    }
}

#[test]
fn seccomp_profile_denies_socket_calls() {
    let profile = serde_json::json!({
        "defaultAction": "SCMP_ACT_ERRNO",
        "syscalls": [
            { "action": "SCMP_ACT_ALLOW", "names": ["read", "socket", "bind", "write"] },
            { "action": "SCMP_ACT_ERRNO", "names": ["kexec_load"] }
        ]
    });
    let out = spike_s3_sandbox::deny_network_syscalls(profile).expect("profile");
    let groups = out["syscalls"].as_array().expect("syscalls");
    assert_eq!(groups[0]["action"], "SCMP_ACT_ERRNO");
    let denied: Vec<&str> = groups[0]["names"]
        .as_array()
        .expect("names")
        .iter()
        .filter_map(|item| item.as_str())
        .collect();
    assert!(denied.contains(&"socket"));
    assert!(denied.contains(&"bind"));
    assert!(denied.contains(&"listen"));
    assert!(denied.contains(&"connect"));
    let allow = &groups[1];
    assert_eq!(allow["action"], "SCMP_ACT_ALLOW");
    let allowed: Vec<&str> = allow["names"]
        .as_array()
        .expect("names")
        .iter()
        .filter_map(|item| item.as_str())
        .collect();
    assert_eq!(allowed, vec!["read", "write"]);
}

#[test]
fn probe_request_is_jsonrpc_2() {
    let text = probe_request(
        "/granted/ok.txt",
        "/secret/no.txt",
        "/tmp/marker/no.txt",
        "/granted/ok.txt",
    );
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["jsonrpc"], "2.0");
    assert_eq!(value["id"], 1);
    assert_eq!(value["method"], "probe");
    assert_eq!(value["params"]["write"], "/granted/ok.txt");
}

#[test]
fn denial_source_names_the_mechanism() {
    assert_eq!(
        spike_s3_sandbox::denial_source("No such file or directory (os error 2)"),
        "guest-std-enoent"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("No such file or directory (os error 44)"),
        "guest-std-enoent"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("Operation not permitted (os error 1)"),
        "seccomp-flag-eperm"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("operation not supported on this platform"),
        "guest-std"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("Read-only file system (os error 30)"),
        "mount-flag-erofs"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("Permission denied (os error 13)"),
        "guest-std-eacces"
    );
    assert_eq!(
        spike_s3_sandbox::denial_source("Connection refused (os error 111)"),
        "loopback-stack"
    );
}

#[test]
fn library_source_does_not_listen() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(&src).expect("src") {
        let entry = entry.expect("entry");
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "bin" {
            continue;
        }
        let text = std::fs::read_to_string(entry.path()).expect("read");
        assert!(
            !text.contains("TcpListener"),
            "{} names TcpListener",
            entry.path().display()
        );
    }
}
