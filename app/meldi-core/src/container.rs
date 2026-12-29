// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container adapter for one granted file and one module start.
//! Runtime argv belongs in this adapter, not in the grant check.
//! No checked-fd handoff exists. This adapter emits no mount.
//! Podman and Docker spawn live in those adapters. This file builds argv.
//! It does not listen. It does not open a socket.
//! It does not implement crypto.

use crate::hold::{HoldError, PathHoldPlan};
use crate::module_gate::{ContainerRuntime, ModuleStartPlan};
use crate::port::{ModuleStdioPipes, NopPort, SandboxPort};

pub(crate) struct ContainerAdapter;

impl SandboxPort for ContainerAdapter {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        let _ = (plan, container_runtime_argv());
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, plan: &ModuleStartPlan) -> Result<(), String> {
        match plan.runtime() {
            ContainerRuntime::Podman => crate::podman::PodmanAdapter.start_module(plan),
            ContainerRuntime::Docker => crate::docker::DockerAdapter.start_module(plan),
        }
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        if crate::podman::has_running() {
            return crate::podman::PodmanAdapter.attach_stdio();
        }
        if crate::docker::has_running() {
            return crate::docker::DockerAdapter.attach_stdio();
        }
        Err("no stdio".to_string())
    }

    fn stop_module(&mut self) -> Result<(), String> {
        let podman = crate::podman::PodmanAdapter.stop_module();
        let docker = crate::docker::DockerAdapter.stop_module();
        match (podman, docker) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(err), Ok(())) | (Ok(()), Err(err)) => Err(err),
            (Err(podman_err), Err(_)) => Err(podman_err),
        }
    }
}

impl ContainerAdapter {
    fn stop_after_stub(&mut self) -> Result<(), String> {
        self.stop_module()
    }
}

/// Build container runtime argv.
/// No handoff exists, so this function returns no argv and no mount.
pub(crate) fn container_runtime_argv() -> Result<Vec<String>, HoldError> {
    let _ = (
        frozen_isolation_flags(),
        crate::podman::podman_image_ref(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        ),
        crate::docker::docker_image_ref(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        ),
        crate::podman::PodmanAdapter,
        crate::docker::DockerAdapter,
        ContainerAdapter.stop_after_stub(),
        crate::podman::PodmanAdapter.stop_module(),
        crate::docker::DockerAdapter.stop_module(),
        NopPort.stop_module(),
    );
    Err(HoldError::NoHandoff)
}

/// Isolation flags frozen for both Podman and Docker.
pub(crate) fn frozen_isolation_flags() -> [&'static str; 7] {
    [
        CONTAINER_CPUS,
        CONTAINER_MEMORY,
        CONTAINER_PIDS,
        CONTAINER_USER,
        CONTAINER_PULL,
        CONTAINER_SCRATCH_GUEST,
        "30",
    ]
}

/// Argv after the runtime binary. The image is local and pinned by digest.
/// `--pull=never` blocks a registry pull. Network stays off unless the plan grants it.
pub(crate) fn module_run_argv(
    plan: &ModuleStartPlan,
    container_name: &str,
) -> Result<Vec<String>, String> {
    if !container_name_ok(container_name) {
        return Err("bad container name".to_string());
    }
    check_scratch_host(plan.scratch_host())?;
    let image = crate::module_gate::local_image_ref(plan.image().name(), plan.image().digest())?;
    let mut argv = vec![
        "run".to_string(),
        "-d".to_string(),
        "-i".to_string(),
        "--rm".to_string(),
        "--name".to_string(),
        container_name.to_string(),
        format!("--cpus={}", CONTAINER_CPUS),
        format!("--memory={}", CONTAINER_MEMORY),
        format!("--pids-limit={}", CONTAINER_PIDS),
        "--user".to_string(),
        CONTAINER_USER.to_string(),
        format!("--pull={}", CONTAINER_PULL),
        "--read-only".to_string(),
        "--cap-drop=ALL".to_string(),
        "--security-opt=no-new-privileges".to_string(),
        "--mount".to_string(),
        format!(
            "type=bind,source={},destination={}",
            plan.scratch_host(),
            CONTAINER_SCRATCH_GUEST
        ),
    ];
    if plan.network() {
        argv.push("--network=bridge".to_string());
    } else {
        argv.push("--network=none".to_string());
    }
    argv.push(image);
    Ok(argv)
}

pub(crate) fn container_name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    name.len() <= 64
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-')
}

pub(crate) fn check_scratch_host(path: &str) -> Result<(), String> {
    if path.is_empty() || !path.starts_with('/') || path.contains("..") {
        return Err("bad scratch".to_string());
    }
    if path.chars().any(|ch| {
        ch == '\0' || ch == ',' || ch == ':' || ch == '\\' || ch.is_whitespace() || ch.is_control()
    }) {
        return Err("bad scratch".to_string());
    }
    if path == "/root"
        || path.starts_with("/root/")
        || path == "/home"
        || path.starts_with("/home/")
    {
        return Err("host home".to_string());
    }
    Ok(())
}

pub(crate) fn digest_hex(digest: &str) -> Option<&str> {
    digest.strip_prefix("sha256:")
}

pub(crate) fn digest_matches(candidate: &str, want: &str) -> bool {
    let Some(want_hex) = digest_hex(want) else {
        return false;
    };
    let got = candidate
        .trim()
        .rsplit('@')
        .next()
        .unwrap_or(candidate)
        .trim();
    let got_hex = digest_hex(got).unwrap_or(got);
    got_hex.eq_ignore_ascii_case(want_hex)
}

/// Frozen isolation flags for both shipped container adapters.
/// Spike S3 recorded memory, pids, and the 30 second host kill.
/// `--cpus=1` is the Wave 0 CPU floor. `--pull=never` blocks a registry pull.
pub(crate) const CONTAINER_CPUS: &str = "1";
pub(crate) const CONTAINER_MEMORY: &str = "128m";
pub(crate) const CONTAINER_PIDS: &str = "32";
pub(crate) const CONTAINER_TIME_SECS: u64 = 30;
const _: u64 = CONTAINER_TIME_SECS;
pub(crate) const CONTAINER_USER: &str = "65534:65534";
pub(crate) const CONTAINER_PULL: &str = "never";
pub(crate) const CONTAINER_SCRATCH_GUEST: &str = "/scratch";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module_gate::{LocalImage, ModuleStartPlan};

    fn plan(network: bool, scratch: &str) -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, network, scratch).expect("plan")
    }

    #[test]
    fn argv_pins_digest_and_never_pulls() {
        let argv = module_run_argv(&plan(false, "/tmp/scratch"), "meldi-mod-1").expect("argv");
        assert!(argv.iter().any(|arg| arg == "-d"));
        assert!(argv.iter().any(|arg| arg == "-i"));
        assert!(argv.iter().any(|arg| arg == "--pull=never"));
        assert!(argv
            .iter()
            .any(|arg| arg
                == "meldi-echo@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
        assert!(argv.iter().any(|arg| arg == "--network=none"));
        assert!(argv.iter().any(|arg| arg == "--read-only"));
        assert!(argv.iter().any(|arg| arg == "--cap-drop=ALL"));
        assert!(argv.iter().any(|arg| arg == "--cpus=1"));
        assert!(argv.iter().any(|arg| arg == "--memory=128m"));
        assert!(argv.iter().any(|arg| arg == "--pids-limit=32"));
        assert!(argv.iter().any(|arg| arg == "65534:65534"));
        assert!(argv
            .iter()
            .any(|arg| { arg == "type=bind,source=/tmp/scratch,destination=/scratch" }));
        assert!(!argv.iter().any(|arg| arg.contains("/home")));
        assert!(!argv.iter().any(|arg| arg == "--privileged"));
        assert!(!argv.iter().any(|arg| arg.contains("seccomp=unconfined")));
    }

    #[test]
    fn granted_network_uses_bridge_not_host() {
        let argv = module_run_argv(&plan(true, "/tmp/scratch"), "meldi-mod-1").expect("argv");
        assert!(argv.iter().any(|arg| arg == "--network=bridge"));
        assert!(!argv.iter().any(|arg| arg == "--network=none"));
        assert!(!argv.iter().any(|arg| arg == "--network=host"));
    }

    #[test]
    fn host_home_scratch_fails_closed() {
        assert_eq!(
            check_scratch_host("/home/owner").expect_err("home"),
            "host home"
        );
        assert_eq!(check_scratch_host("/root").expect_err("root"), "host home");
    }

    #[test]
    fn apply_granted_path_still_emits_no_mount() {
        let path = crate::hold::plan_granted_path(
            crate::hold::SandboxTier::Container,
            "/granted/ok.txt",
            "/granted/ok.txt",
        )
        .expect("path");
        let mut adapter = ContainerAdapter;
        assert_eq!(
            adapter.apply_granted_path(&path).expect_err("handoff"),
            "no handoff"
        );
        assert_eq!(
            container_runtime_argv().expect_err("argv"),
            HoldError::NoHandoff
        );
    }
}
