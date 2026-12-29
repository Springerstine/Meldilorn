// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Argv for one local digest-pinned module start.
//! `--` sits before the image. Scratch is the stored canonical path.
//! Argv-failure tests go through `start_runtime` in the Podman and Docker adapters.

use meldi_core::{confirm_scratch_mount, local_image_ref, ModuleStartPlan};

/// Isolation flags frozen for both Podman and Docker.
pub(crate) const CONTAINER_CPUS: &str = "1";
pub(crate) const CONTAINER_MEMORY: &str = "128m";
pub(crate) const CONTAINER_PIDS: &str = "32";
pub(crate) const CONTAINER_USER: &str = "65534:65534";
pub(crate) const CONTAINER_PULL: &str = "never";
pub(crate) const CONTAINER_SCRATCH_GUEST: &str = "/scratch";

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

/// Argv after the runtime binary. The image is local and pinned by digest.
/// `--pull=never` blocks a registry pull. Network stays off unless the plan grants it.
pub fn module_run_argv(
    plan: &ModuleStartPlan,
    container_name: &str,
) -> Result<Vec<String>, String> {
    if !container_name_ok(container_name) {
        return Err("bad container name".to_string());
    }
    confirm_scratch_mount(plan.scratch_host())?;
    let image = local_image_ref(plan.image().name(), plan.image().digest())?;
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
    argv.push("-e".to_string());
    argv.push(format!("MELDI_MATH_IMAGE_DIGEST={}", plan.image().digest()));
    argv.push("--".to_string());
    argv.push(image);
    Ok(argv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use meldi_core::{ContainerRuntime, LocalImage};

    fn plan(network: bool) -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, network, "argv", "echo")
            .expect("plan")
    }

    #[test]
    fn argv_pins_digest_and_never_pulls() {
        let start = plan(false);
        let argv = module_run_argv(&start, "meldi-mod-1").expect("argv");
        assert!(argv.iter().any(|arg| arg == "-d"));
        assert!(argv.iter().any(|arg| arg == "-i"));
        assert!(argv.iter().any(|arg| arg == "--pull=never"));
        assert!(argv.iter().any(|arg| arg == "--"));
        let dash = argv.iter().position(|arg| arg == "--").expect("dash");
        assert_eq!(
            argv.get(dash + 1).map(String::as_str),
            Some(
                "meldi-echo@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            )
        );
        assert!(argv.iter().any(|arg| arg == "--network=none"));
        assert!(argv.iter().any(|arg| arg == "--read-only"));
        assert!(argv.iter().any(|arg| arg == "--cap-drop=ALL"));
        assert!(argv.iter().any(|arg| arg == "--cpus=1"));
        assert!(argv.iter().any(|arg| arg == "--memory=128m"));
        assert!(argv.iter().any(|arg| arg == "--pids-limit=32"));
        assert!(argv.iter().any(|arg| arg == "65534:65534"));
        let mount = format!(
            "type=bind,source={},destination=/scratch",
            start.scratch_host()
        );
        assert!(argv.iter().any(|arg| arg == &mount));
        assert!(start.scratch_host().contains("module-scratch"));
        assert!(!argv.iter().any(|arg| arg == "/home" || arg == "/root"));
        assert!(!argv.iter().any(|arg| arg == "--privileged"));
        assert!(!argv.iter().any(|arg| arg.contains("seccomp=unconfined")));
        let digest_env = format!("MELDI_MATH_IMAGE_DIGEST={}", start.image().digest());
        assert!(argv.iter().any(|arg| arg == &digest_env));
        let env_at = argv.iter().position(|arg| arg == &digest_env).expect("env");
        assert!(env_at < dash);
    }

    #[test]
    fn granted_network_uses_bridge_not_host() {
        let argv = module_run_argv(&plan(true), "meldi-mod-1").expect("argv");
        assert!(argv.iter().any(|arg| arg == "--network=bridge"));
        assert!(!argv.iter().any(|arg| arg == "--network=none"));
        assert!(!argv.iter().any(|arg| arg == "--network=host"));
    }
}
