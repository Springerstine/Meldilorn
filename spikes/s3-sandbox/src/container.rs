// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Podman and Docker tiers. The same manifest. No published port.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::core::{Approval, Core};
use crate::jsonrpc::probe_request;
use crate::listen::{listen_diff, listening_set};
use crate::manifest::Manifest;
use crate::port::SandboxPort;
use crate::process::{command_version, run_with_stdin, vet_no_listen};
use crate::report::TierReport;
use crate::wasm::{fill_from_child, prepare_layout};

const BASE_SECCOMP: &str = "/usr/share/containers/seccomp.json";
const NETWORK_SYSCALLS: &[&str] = &[
    "accept",
    "accept4",
    "bind",
    "connect",
    "listen",
    "socket",
    "socketpair",
];

pub const CONTAINER_USER: &str = "65534:65534";

pub fn container_argv(
    runtime: &str,
    image_or_root: &str,
    grant_dir: &Path,
    seccomp: Option<&Path>,
    docker: bool,
) -> Vec<String> {
    let mut argv = vec![
        runtime.to_string(),
        "run".to_string(),
        "--rm".to_string(),
        "-i".to_string(),
        "--network=none".to_string(),
        "--user".to_string(),
        CONTAINER_USER.to_string(),
        "--read-only".to_string(),
        "--cap-drop=ALL".to_string(),
        "--security-opt=no-new-privileges".to_string(),
        "--pids-limit=32".to_string(),
        "--memory=128m".to_string(),
        "--volume".to_string(),
        format!("{}:/granted:ro", grant_dir.display()),
    ];
    if let Some(seccomp) = seccomp {
        argv.push(format!("--security-opt=seccomp={}", seccomp.display()));
    }
    if docker {
        argv.push(image_or_root.to_string());
    } else {
        argv.push("--rootfs".to_string());
        argv.push(image_or_root.to_string());
    }
    argv.push("/probe".to_string());
    argv
}

struct ContainerPort {
    runtime: String,
    probe: PathBuf,
    docker: bool,
    socket_deny: bool,
    purpose: String,
    calls: u32,
}

impl SandboxPort for ContainerPort {
    fn name(&self) -> &'static str {
        if self.docker {
            "docker"
        } else {
            "podman"
        }
    }

    fn apply(&mut self, _grant: &crate::core::Grant) -> Result<(), String> {
        self.calls += 1;
        Ok(())
    }

    fn start(&mut self, manifest: &Manifest) -> Result<TierReport, String> {
        self.calls += 1;
        if manifest.shell || !matches!(manifest.network, crate::manifest::Network::None) {
            return Err("container tier accepts the fixture manifest only".to_string());
        }
        Ok(run_container(self))
    }
}

pub fn run_podman_tier(probe: &Path, manifest: &Manifest, approval: Approval) -> TierReport {
    run_container_tier("podman", probe, manifest, approval, false, true, "tier")
}

pub fn run_docker_tier(probe: &Path, manifest: &Manifest, approval: Approval) -> TierReport {
    run_container_tier("docker", probe, manifest, approval, true, true, "tier")
}

pub fn run_podman_network_none(
    probe: &Path,
    manifest: &Manifest,
    approval: Approval,
) -> TierReport {
    run_container_tier(
        "podman",
        probe,
        manifest,
        approval,
        false,
        false,
        "network-none-loopback",
    )
}

pub fn run_docker_network_none(
    probe: &Path,
    manifest: &Manifest,
    approval: Approval,
) -> TierReport {
    run_container_tier(
        "docker",
        probe,
        manifest,
        approval,
        true,
        false,
        "network-none-loopback",
    )
}

fn run_container_tier(
    runtime: &str,
    probe: &Path,
    manifest: &Manifest,
    approval: Approval,
    docker: bool,
    socket_deny: bool,
    purpose: &str,
) -> TierReport {
    let started = Instant::now();
    let mut port = ContainerPort {
        runtime: runtime.to_string(),
        probe: probe.to_path_buf(),
        docker,
        socket_deny,
        purpose: purpose.to_string(),
        calls: 0,
    };
    let core = Core::new(manifest.clone(), approval);
    match core.start(&mut port) {
        Ok(mut report) => {
            report.adapter_called = port.calls > 0;
            if report.wall_ms == 0 {
                report.wall_ms = started.elapsed().as_millis();
            }
            report
        }
        Err(err) => {
            let mut report = TierReport::not_run(if docker { "docker" } else { "podman" });
            report.adapter_called = port.calls > 0;
            report.detail = format!("{err:?}");
            report.wall_ms = started.elapsed().as_millis();
            report
        }
    }
}

fn run_container(port: &ContainerPort) -> TierReport {
    let tier = if port.docker { "docker" } else { "podman" };
    let started = Instant::now();
    let mut report = TierReport::not_run(tier);
    report.purpose = port.purpose.clone();
    report.runtime = command_version(&port.runtime);
    report.adapter_called = true;
    let layout = match prepare_layout(tier) {
        Ok(layout) => layout,
        Err(err) => {
            report.detail = err;
            report.wall_ms = started.elapsed().as_millis();
            return report;
        }
    };
    let (root, grant, work, marker) = layout;
    let rootfs = root.join("rootfs");
    if let Err(err) = install_probe(&port.probe, &rootfs) {
        report.detail = err;
        report.wall_ms = started.elapsed().as_millis();
        let _ = fs::remove_dir_all(&root);
        return report;
    }
    let seccomp = if port.socket_deny {
        match write_network_none_seccomp(&root) {
            Ok(path) => Some(path),
            Err(err) => {
                report.detail = err;
                report.wall_ms = started.elapsed().as_millis();
                let _ = fs::remove_dir_all(&root);
                return report;
            }
        }
    } else {
        None
    };
    let (image, image_id, tar_sha) = if port.docker {
        match docker_import(&rootfs) {
            Ok(imported) => imported,
            Err(err) => {
                report.detail = err;
                report.wall_ms = started.elapsed().as_millis();
                let _ = fs::remove_dir_all(&root);
                return report;
            }
        }
    } else {
        (rootfs.display().to_string(), String::new(), String::new())
    };
    report.image_id = image_id;
    report.tar_sha256 = tar_sha;
    let argv = container_argv(
        &port.runtime,
        &image,
        &grant,
        seccomp.as_deref(),
        port.docker,
    );
    report.argv = argv.clone();
    let request = probe_request(
        "/granted/ok.txt",
        "/secret/no.txt",
        &marker.display().to_string(),
        "/granted/ok.txt",
    );
    report.request = request.clone();
    if argv
        .iter()
        .any(|arg| arg.contains(&marker.display().to_string()))
    {
        report.detail = "argv contains the host marker path".to_string();
        cleanup(port.docker, &image, &root);
        report.wall_ms = started.elapsed().as_millis();
        return report;
    }
    if !argv.iter().any(|arg| arg == "--network=none") {
        report.detail = "argv missing --network=none".to_string();
        cleanup(port.docker, &image, &root);
        report.wall_ms = started.elapsed().as_millis();
        return report;
    }
    if let Err(err) = vet_no_listen(&argv) {
        report.detail = err;
        cleanup(port.docker, &image, &root);
        report.wall_ms = started.elapsed().as_millis();
        return report;
    }
    let before = match listening_set() {
        Ok(set) => set,
        Err(err) => {
            report.detail = err;
            cleanup(port.docker, &image, &root);
            report.wall_ms = started.elapsed().as_millis();
            return report;
        }
    };
    match run_with_stdin(&argv, &work, &request, Duration::from_secs(30)) {
        Ok(child) => fill_from_child(
            &mut report,
            child.stdout,
            child.stderr,
            child.status,
            child.timed_out,
        ),
        Err(err) => report.detail = err,
    }
    match listening_set() {
        Ok(after) => report.listen_diff = listen_diff(&before, &after),
        Err(err) => report.detail = format!("{} {err}", report.detail),
    }
    cleanup(port.docker, &image, &root);
    report.wall_ms = started.elapsed().as_millis();
    report.judge();
    report
}

/// Deny socket calls in a copy of the base seccomp profile.
/// The base file is the Podman profile on this machine.
pub fn deny_network_syscalls(mut profile: Value) -> Result<Value, String> {
    let groups = profile
        .get_mut("syscalls")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "seccomp profile has no syscalls array".to_string())?;
    for group in groups.iter_mut() {
        if group.get("action").and_then(Value::as_str) != Some("SCMP_ACT_ALLOW") {
            continue;
        }
        let Some(names) = group.get_mut("names").and_then(Value::as_array_mut) else {
            continue;
        };
        names.retain(|name| {
            name.as_str()
                .map(|item| !NETWORK_SYSCALLS.contains(&item))
                .unwrap_or(true)
        });
    }
    groups.retain(|group| {
        group
            .get("names")
            .and_then(Value::as_array)
            .map(|names| !names.is_empty())
            .unwrap_or(true)
    });
    groups.insert(
        0,
        serde_json::json!({
            "names": NETWORK_SYSCALLS,
            "action": "SCMP_ACT_ERRNO",
            "errnoRet": 1
        }),
    );
    Ok(profile)
}

fn write_network_none_seccomp(dir: &Path) -> Result<PathBuf, String> {
    let text = fs::read_to_string(BASE_SECCOMP).map_err(|err| format!("{BASE_SECCOMP}: {err}"))?;
    let profile: Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;
    let profile = deny_network_syscalls(profile)?;
    let path = dir.join("seccomp.json");
    let body = serde_json::to_vec(&profile).map_err(|err| err.to_string())?;
    fs::write(&path, body).map_err(|err| err.to_string())?;
    Ok(path)
}

fn install_probe(probe: &Path, rootfs: &Path) -> Result<(), String> {
    fs::create_dir_all(rootfs).map_err(|err| err.to_string())?;
    let dest = rootfs.join("probe");
    fs::copy(probe, &dest).map_err(|err| format!("copy probe: {err}"))?;
    let mut perms = fs::metadata(&dest)
        .map_err(|err| err.to_string())?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&dest, perms).map_err(|err| err.to_string())?;
    Ok(())
}

fn docker_import(rootfs: &Path) -> Result<(String, String, String), String> {
    let tag = format!("meldilorn-s3-spike:p{}", std::process::id());
    let tar_path = rootfs
        .parent()
        .ok_or_else(|| "rootfs has no parent".to_string())?
        .join("root.tar");
    let tar = Command::new("tar")
        .arg("-C")
        .arg(rootfs)
        .arg("-cf")
        .arg(&tar_path)
        .arg(".")
        .output()
        .map_err(|err| format!("tar: {err}"))?;
    if !tar.status.success() {
        return Err(format!(
            "tar failed: {}",
            String::from_utf8_lossy(&tar.stderr)
        ));
    }
    let import = Command::new("docker")
        .arg("import")
        .arg(&tar_path)
        .arg(&tag)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("docker import: {err}"))?;
    if !import.status.success() {
        return Err(format!(
            "docker import failed: {}",
            String::from_utf8_lossy(&import.stderr)
        ));
    }
    let image_id = String::from_utf8_lossy(&import.stdout).trim().to_string();
    let sum = Command::new("sha256sum")
        .arg(&tar_path)
        .output()
        .map_err(|err| format!("sha256sum: {err}"))?;
    if !sum.status.success() {
        return Err(format!(
            "sha256sum failed: {}",
            String::from_utf8_lossy(&sum.stderr)
        ));
    }
    let tar_sha = String::from_utf8_lossy(&sum.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    Ok((tag, image_id, tar_sha))
}

fn cleanup(docker: bool, image: &str, root: &Path) {
    if docker {
        let _ = Command::new("docker")
            .args(["rmi", "-f", image])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = fs::remove_dir_all(root);
}
