// SPDX-License-Identifier: Apache-2.0 OR MIT

use spike_s3_sandbox::{
    fixture_manifest, run_docker_network_none, run_docker_tier, run_podman_network_none,
    run_podman_tier, run_wasm_tier, Approval, TierReport,
};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
#[ignore = "needs S3_WASMTIME, S3_GUEST_WASM, and S3_PROBE"]
fn tiers_record_each_field() {
    let wasmtime = env_path("S3_WASMTIME");
    let guest = env_path("S3_GUEST_WASM");
    let probe = env_path("S3_PROBE");
    let log_path = env::var("S3_RESULTS_PATH").ok();
    assert_worktree_clean(log_path.as_deref());
    let manifest = fixture_manifest();
    let wasm = run_wasm_tier(&wasmtime, &guest, &manifest, Approval::Allow);
    let podman = run_podman_tier(&probe, &manifest, Approval::Allow);
    let docker = run_docker_tier(&probe, &manifest, Approval::Allow);
    let podman_open = run_podman_network_none(&probe, &manifest, Approval::Allow);
    let docker_open = run_docker_network_none(&probe, &manifest, Approval::Allow);
    let stamp = stamp(
        &wasmtime,
        &guest,
        &probe,
        &[&podman, &docker, &podman_open, &docker_open],
    );
    let text = format!(
        "{{\n  \"stamp\": {},\n  \"tiers\": {},\n  \"network_none_loopback\": {}\n}}\n",
        embed(&stamp),
        embed(&serde_json::json!([&wasm, &podman, &docker])),
        embed(&serde_json::json!([&podman_open, &docker_open]))
    );
    println!("{text}");
    if let Some(path) = &log_path {
        std::fs::write(path, format!("{text}\n")).expect("write results");
        println!("S3_RESULTS_WROTE={path}");
    }
    assert!(wasm.jsonrpc_ok, "wasm jsonrpc {}", wasm.detail);
    assert!(wasm.granted_ok && wasm.granted_body == "s3-ok");
    assert!(wasm.listen_diff.is_empty(), "{:?}", wasm.listen_diff);
    if wasm.write_ok {
        assert!(
            !wasm.write_finding.is_empty(),
            "wasmtime write succeeded and the finding text is empty"
        );
    }
    for row in [&podman, &docker] {
        assert!(row.jsonrpc_ok, "{} {}", row.tier, row.detail);
        assert!(
            row.granted_ok && row.granted_body == "s3-ok",
            "{}",
            row.tier
        );
        assert!(!row.write_ok, "{} write {}", row.tier, row.write_error);
        assert!(row.argv.iter().any(|arg| arg == "--user"), "{}", row.tier);
        assert!(
            row.argv.iter().any(|arg| arg == "65534:65534"),
            "{}",
            row.tier
        );
        assert!(
            row.listen_diff.is_empty(),
            "{} {:?}",
            row.tier,
            row.listen_diff
        );
        assert!(!row.argv.iter().any(|arg| arg.contains("marker")));
    }
    for row in [&podman_open, &docker_open] {
        assert_eq!(row.purpose, "network-none-loopback");
        assert!(row.jsonrpc_ok, "{} {}", row.tier, row.detail);
        assert!(row.argv.iter().any(|arg| arg == "--network=none"));
        assert!(row.argv.iter().any(|arg| arg == "--user"));
        assert!(!row.argv.iter().any(|arg| arg.contains("seccomp=")));
        assert!(
            row.listen_diff.is_empty(),
            "{} {:?}",
            row.tier,
            row.listen_diff
        );
    }
}

fn embed(value: &serde_json::Value) -> String {
    let pretty = serde_json::to_string_pretty(value).expect("json");
    let mut lines = pretty.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let rest: Vec<String> = lines.map(|line| format!("  {line}")).collect();
    if rest.is_empty() {
        first.to_string()
    } else {
        format!("{first}\n{}", rest.join("\n"))
    }
}

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(env::var(name).unwrap_or_else(|_| panic!("set {name}")))
}

fn assert_worktree_clean(log_path: Option<&str>) {
    let out = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .expect("git status");
    let text = String::from_utf8_lossy(&out.stdout);
    let log_name = log_path
        .map(|path| {
            Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_default();
    let dirty: Vec<&str> = text
        .lines()
        .filter(|line| {
            if log_name.is_empty() {
                return true;
            }
            !line.contains(&log_name)
        })
        .collect();
    assert!(
        dirty.is_empty(),
        "the worktree is dirty, so the log would not name a committed sha: {dirty:?}"
    );
}

fn stamp(wasmtime: &Path, guest: &Path, probe: &Path, rows: &[&TierReport]) -> serde_json::Value {
    let sha = command_text("git", &["rev-parse", "HEAD"]);
    let utc = command_text("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]);
    let mut images = Vec::new();
    for row in rows {
        if !row.image_id.is_empty() {
            images.push(serde_json::json!({
                "tier": row.tier,
                "purpose": row.purpose,
                "image_id": row.image_id,
                "tar_sha256": row.tar_sha256,
            }));
        }
    }
    serde_json::json!({
        "code_sha": sha.trim(),
        "utc": utc.trim(),
        "tools": {
            "rustc": command_text("rustc", &["--version"]).trim(),
            "wasmtime": command_text(wasmtime.to_str().unwrap_or("wasmtime"), &["--version"]).trim(),
            "podman": command_text("podman", &["--version"]).trim(),
            "docker": command_text("docker", &["--version"]).trim(),
        },
        "sha256": {
            "wasmtime": sha256_file(wasmtime),
            "guest_wasm": sha256_file(guest),
            "probe": sha256_file(probe),
        },
        "images": images,
    })
}

fn command_text(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let err = String::from_utf8_lossy(&out.stderr);
            if text.trim().is_empty() {
                err.trim().to_string()
            } else {
                text.trim().to_string()
            }
        }
        Err(err) => format!("{program}: {err}"),
    }
}

fn sha256_file(path: &Path) -> String {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("sha256sum");
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}
