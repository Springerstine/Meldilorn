// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core check before a container adapter starts a module.
//! The adapter must not replace this check.
//! Network stays off unless the manifest grants it and offline-only is off.

use crate::contract::PermissionManifest;
use crate::grant::{check_network_grant, Approval, CoreDeny};
use crate::port::SandboxPort;

/// Shipped container runtimes. ADR-0008 keeps both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerRuntime {
    Podman,
    Docker,
}

impl ContainerRuntime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Podman => "podman",
            Self::Docker => "docker",
        }
    }
}

/// One local image. The host already holds it. The digest pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalImage {
    name: String,
    digest: String,
}

impl LocalImage {
    pub fn parse(name: &str, digest: &str) -> Result<Self, ModuleGateError> {
        if name.is_empty() || name.contains('@') || name.contains('/') || name.contains("..") {
            return Err(ModuleGateError::BadImage);
        }
        if !digest_ok(digest) {
            return Err(ModuleGateError::BadImage);
        }
        Ok(Self {
            name: name.to_string(),
            digest: digest.to_string(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn reference(&self) -> String {
        format!("{}@{}", self.name, self.digest)
    }
}

/// Plan for one module start. Scratch is one writable host volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleStartPlan {
    runtime: ContainerRuntime,
    image: LocalImage,
    network: bool,
    scratch_host: String,
}

impl ModuleStartPlan {
    pub fn new(
        runtime: ContainerRuntime,
        image: LocalImage,
        network: bool,
        scratch_host: &str,
    ) -> Result<Self, ModuleGateError> {
        if scratch_host.is_empty() || scratch_host.contains("..") {
            return Err(ModuleGateError::BadScratch);
        }
        if home_mount(scratch_host) {
            return Err(ModuleGateError::HostHome);
        }
        Ok(Self {
            runtime,
            image,
            network,
            scratch_host: scratch_host.to_string(),
        })
    }

    pub fn runtime(&self) -> ContainerRuntime {
        self.runtime
    }

    pub fn image(&self) -> &LocalImage {
        &self.image
    }

    pub fn network(&self) -> bool {
        self.network
    }

    pub fn scratch_host(&self) -> &str {
        &self.scratch_host
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleGateError {
    OwnerDenied,
    NotInManifest,
    OfflineOnly,
    BadImage,
    BadScratch,
    HostHome,
    Adapter,
}

/// Build `name@sha256:<64 hex>`. A tag alone is refused.
pub fn local_image_ref(name: &str, digest: &str) -> Result<String, String> {
    LocalImage::parse(name, digest)
        .map(|image| image.reference())
        .map_err(|_| "bad image".to_string())
}

/// Check the permission list and the owner approval, then call the adapter.
pub(crate) fn start_checked(
    approval: Approval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &mut dyn SandboxPort,
) -> Result<(), ModuleGateError> {
    check_module_start(approval, manifest, offline_only, plan)?;
    port.start_module(plan)
        .map_err(|_| ModuleGateError::Adapter)
}

pub fn check_module_start(
    approval: Approval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
) -> Result<(), ModuleGateError> {
    if approval != Approval::Allow {
        return Err(ModuleGateError::OwnerDenied);
    }
    check_manifest_lists(manifest)?;
    if !backend_allowed(manifest, plan.runtime()) {
        return Err(ModuleGateError::NotInManifest);
    }
    if plan.network() {
        if !manifest.network {
            return Err(ModuleGateError::NotInManifest);
        }
        check_network_grant(offline_only).map_err(|deny| match deny {
            CoreDeny::OfflineOnly => ModuleGateError::OfflineOnly,
            _ => ModuleGateError::NotInManifest,
        })?;
    }
    Ok(())
}

/// A method that needs a permission fails when the manifest omits it.
pub(crate) fn check_method_permission(
    manifest: &PermissionManifest,
    method: &str,
) -> Result<(), ModuleGateError> {
    if method.is_empty() || method.contains("..") {
        return Err(ModuleGateError::NotInManifest);
    }
    if method_needs_network(method) && !manifest.network {
        return Err(ModuleGateError::NotInManifest);
    }
    if method_needs_shell(method) && !manifest.shell {
        return Err(ModuleGateError::NotInManifest);
    }
    if let Some(path) = method_file_path(method) {
        if !manifest.files.iter().any(|granted| granted == path) {
            return Err(ModuleGateError::NotInManifest);
        }
    }
    if let Some(secret) = method_secret_name(method) {
        if !manifest.secrets.iter().any(|granted| granted == secret) {
            return Err(ModuleGateError::NotInManifest);
        }
    }
    Ok(())
}

fn check_manifest_lists(manifest: &PermissionManifest) -> Result<(), ModuleGateError> {
    const LIST_MAX: usize = 64;
    const NAME_MAX: usize = 256;
    if manifest.files.len() > LIST_MAX
        || manifest.secrets.len() > LIST_MAX
        || manifest.sandbox_backends.len() > LIST_MAX
    {
        return Err(ModuleGateError::NotInManifest);
    }
    if manifest
        .files
        .iter()
        .chain(manifest.secrets.iter())
        .chain(manifest.sandbox_backends.iter())
        .any(|item| item.is_empty() || item.len() > NAME_MAX)
    {
        return Err(ModuleGateError::NotInManifest);
    }
    Ok(())
}

fn backend_allowed(manifest: &PermissionManifest, runtime: ContainerRuntime) -> bool {
    manifest
        .sandbox_backends
        .iter()
        .any(|backend| backend == runtime.as_str())
}

fn method_needs_network(method: &str) -> bool {
    method == "network" || method.starts_with("network.")
}

fn method_needs_shell(method: &str) -> bool {
    method == "shell" || method.starts_with("shell.")
}

fn method_file_path(method: &str) -> Option<&str> {
    method.strip_prefix("file:")
}

fn method_secret_name(method: &str) -> Option<&str> {
    method.strip_prefix("secret:")
}

fn digest_ok(digest: &str) -> bool {
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn home_mount(path: &str) -> bool {
    path == "/root" || path.starts_with("/root/") || path.starts_with("/home/") || path == "/home"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::SpyPort;

    fn manifest(network: bool) -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network,
            shell: false,
            secrets: Vec::new(),
            sandbox_backends: vec!["podman".to_string(), "docker".to_string()],
        }
    }

    fn plan(network: bool) -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, network, "/tmp/scratch")
            .expect("plan")
    }

    #[test]
    fn deny_without_approval_leaves_the_adapter_uncalled() {
        let mut spy = SpyPort::default();
        let err = start_checked(
            Approval::Deny,
            &manifest(false),
            false,
            &plan(false),
            &mut spy,
        )
        .expect_err("deny");
        assert_eq!(err, ModuleGateError::OwnerDenied);
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn network_needs_the_manifest_and_offline_off() {
        let mut spy = SpyPort::default();
        let err = start_checked(
            Approval::Allow,
            &manifest(false),
            false,
            &plan(true),
            &mut spy,
        )
        .expect_err("manifest");
        assert_eq!(err, ModuleGateError::NotInManifest);
        let err = start_checked(
            Approval::Allow,
            &manifest(true),
            true,
            &plan(true),
            &mut spy,
        )
        .expect_err("offline");
        assert_eq!(err, ModuleGateError::OfflineOnly);
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn allow_calls_the_adapter_after_the_check() {
        let mut spy = SpyPort::default();
        let err = start_checked(
            Approval::Allow,
            &manifest(false),
            false,
            &plan(false),
            &mut spy,
        )
        .expect_err("stub");
        assert_eq!(err, ModuleGateError::Adapter);
        assert_eq!(spy.start_calls, 1);
    }

    #[test]
    fn a_tag_without_a_digest_is_refused() {
        assert!(LocalImage::parse("meldi-echo", "latest").is_err());
        assert!(LocalImage::parse("meldi-echo:latest", "sha256:abcd").is_err());
    }

    #[test]
    fn a_host_home_scratch_is_refused() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        assert_eq!(
            ModuleStartPlan::new(ContainerRuntime::Docker, image, false, "/home/owner")
                .expect_err("home"),
            ModuleGateError::HostHome
        );
    }

    #[test]
    fn a_runtime_missing_from_the_manifest_is_refused() {
        let mut held = manifest(false);
        held.sandbox_backends = vec!["docker".to_string()];
        let mut spy = SpyPort::default();
        let err = start_checked(Approval::Allow, &held, false, &plan(false), &mut spy)
            .expect_err("backend");
        assert_eq!(err, ModuleGateError::NotInManifest);
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_shell_method_needs_the_shell_grant() {
        let err = check_method_permission(&manifest(false), "shell.run").expect_err("shell");
        assert_eq!(err, ModuleGateError::NotInManifest);
        check_method_permission(&manifest(false), "echo").expect("echo");
    }
}
