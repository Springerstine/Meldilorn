// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core check before a container adapter starts a module.
//! The adapter must not replace this check.
//! Network stays off unless the manifest grants it and offline-only is off.
//! Approval::Allow binds to the module digest, the manifest, and the plan.

use crate::contract::PermissionManifest;
use crate::grant::{check_network_grant, Approval, CoreDeny};
use crate::port::SandboxPort;
use crate::safety::{AuditPort, AuditRow, Outcome};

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
        if !image_name_ok(name) {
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
    profile_id: String,
    module_id: String,
    scratch_host: String,
}

impl ModuleStartPlan {
    pub fn new(
        runtime: ContainerRuntime,
        image: LocalImage,
        network: bool,
        profile_id: &str,
        module_id: &str,
    ) -> Result<Self, ModuleGateError> {
        if !name_token_ok(profile_id) || !name_token_ok(module_id) {
            return Err(ModuleGateError::BadScratch);
        }
        let scratch_host = crate::container::prepare_module_scratch(profile_id, module_id)
            .map_err(|err| match err.as_str() {
                "host home" => ModuleGateError::HostHome,
                _ => ModuleGateError::BadScratch,
            })?;
        Ok(Self {
            runtime,
            image,
            network,
            profile_id: profile_id.to_string(),
            module_id: module_id.to_string(),
            scratch_host,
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

    pub fn profile_id(&self) -> &str {
        &self.profile_id
    }

    pub fn module_id(&self) -> &str {
        &self.module_id
    }

    pub fn scratch_host(&self) -> &str {
        &self.scratch_host
    }
}

/// Owner approval bound to one digest, one manifest, and one plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleApproval {
    decision: Approval,
    digest: String,
    manifest: PermissionManifest,
    runtime: ContainerRuntime,
    image_name: String,
    network: bool,
    profile_id: String,
    module_id: String,
    scratch_host: String,
}

impl ModuleApproval {
    pub fn bind(decision: Approval, manifest: &PermissionManifest, plan: &ModuleStartPlan) -> Self {
        Self {
            decision,
            digest: plan.image().digest().to_string(),
            manifest: manifest.clone(),
            runtime: plan.runtime(),
            image_name: plan.image().name().to_string(),
            network: plan.network(),
            profile_id: plan.profile_id().to_string(),
            module_id: plan.module_id().to_string(),
            scratch_host: plan.scratch_host().to_string(),
        }
    }

    pub fn decision(&self) -> Approval {
        self.decision
    }

    fn matches(&self, manifest: &PermissionManifest, plan: &ModuleStartPlan) -> bool {
        self.digest == plan.image().digest()
            && self.manifest == *manifest
            && self.runtime == plan.runtime()
            && self.image_name == plan.image().name()
            && self.network == plan.network()
            && self.profile_id == plan.profile_id()
            && self.module_id == plan.module_id()
            && self.scratch_host == plan.scratch_host()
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
    AdapterMissing,
    AdapterStart,
    AdapterBusy,
    AdapterStdio,
    Audit,
}

/// Build `name@sha256:<64 hex>`. A tag alone is refused.
pub fn local_image_ref(name: &str, digest: &str) -> Result<String, String> {
    LocalImage::parse(name, digest)
        .map(|image| image.reference())
        .map_err(|_| "bad image".to_string())
}

/// Check the permission list and the owner approval, then call the adapter.
pub fn start_checked(
    approval: &ModuleApproval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &mut dyn SandboxPort,
    audit: &mut dyn AuditPort,
    owner_id: &str,
) -> Result<(), ModuleGateError> {
    if let Err(err) = check_bound_start(approval, manifest, offline_only, plan) {
        let _ = audit.append(AuditRow::module_event(
            owner_id,
            Outcome::Deny,
            "module-deny",
        ));
        return Err(err);
    }
    match port.start_module(plan) {
        Ok(()) => {
            audit
                .append(AuditRow::module_event(
                    owner_id,
                    Outcome::Allow,
                    "module-start",
                ))
                .map_err(|_| ModuleGateError::Audit)?;
            Ok(())
        }
        Err(err) => {
            let _ = audit.append(AuditRow::module_event(
                owner_id,
                Outcome::Deny,
                "module-deny",
            ));
            Err(map_adapter_error(&err))
        }
    }
}

pub fn stop_checked(
    port: &mut dyn SandboxPort,
    audit: &mut dyn AuditPort,
    owner_id: &str,
) -> Result<(), ModuleGateError> {
    let stop = port.stop_module().map_err(|err| map_adapter_error(&err));
    audit
        .append(AuditRow::module_event(
            owner_id,
            Outcome::Allow,
            "module-stop",
        ))
        .map_err(|_| ModuleGateError::Audit)?;
    stop
}

pub fn check_module_start(
    approval: Approval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
) -> Result<(), ModuleGateError> {
    let bound = ModuleApproval::bind(approval, manifest, plan);
    check_bound_start(&bound, manifest, offline_only, plan)
}

pub(crate) fn check_bound_start(
    approval: &ModuleApproval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
) -> Result<(), ModuleGateError> {
    if approval.decision() != Approval::Allow {
        return Err(ModuleGateError::OwnerDenied);
    }
    if !approval.matches(manifest, plan) {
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

/// A method that is not on the manifest list is denied.
pub fn check_method_permission(
    manifest: &PermissionManifest,
    method: &str,
) -> Result<(), ModuleGateError> {
    if method.is_empty() || method.contains("..") {
        return Err(ModuleGateError::NotInManifest);
    }
    if !manifest.methods.iter().any(|allowed| allowed == method) {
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

pub(crate) fn map_adapter_error(err: &str) -> ModuleGateError {
    if err.ends_with(" missing") || err == "docker missing" || err == "podman missing" {
        return ModuleGateError::AdapterMissing;
    }
    if err == "module already running" {
        return ModuleGateError::AdapterBusy;
    }
    if err.contains("start failed") {
        return ModuleGateError::AdapterStart;
    }
    if err == "missing pipe" || err == "no stdio" {
        return ModuleGateError::AdapterStdio;
    }
    ModuleGateError::Adapter
}

fn check_manifest_lists(manifest: &PermissionManifest) -> Result<(), ModuleGateError> {
    const LIST_MAX: usize = 64;
    const NAME_MAX: usize = 256;
    if manifest.files.len() > LIST_MAX
        || manifest.secrets.len() > LIST_MAX
        || manifest.methods.len() > LIST_MAX
        || manifest.sandbox_backends.len() > LIST_MAX
    {
        return Err(ModuleGateError::NotInManifest);
    }
    if manifest
        .files
        .iter()
        .chain(manifest.secrets.iter())
        .chain(manifest.methods.iter())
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

fn image_name_ok(name: &str) -> bool {
    name_token_ok(name) && name.len() <= 128
}

fn name_token_ok(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    name.len() <= 128
        && chars.all(|ch| {
            ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-')
        })
}

#[cfg(test)]
pub(crate) struct MemoryAudit {
    pub rows: Vec<AuditRow>,
}

#[cfg(test)]
impl MemoryAudit {
    pub(crate) fn new() -> Self {
        Self { rows: Vec::new() }
    }
}

#[cfg(test)]
impl AuditPort for MemoryAudit {
    fn append(&mut self, row: AuditRow) -> Result<(), crate::safety::AuditError> {
        self.rows.push(row);
        Ok(())
    }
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
            methods: vec!["echo".to_string(), "shell.run".to_string()],
            sandbox_backends: vec!["podman".to_string(), "docker".to_string()],
        }
    }

    fn plan(network: bool) -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, network, "gate", "echo")
            .expect("plan")
    }

    fn allow(plan: &ModuleStartPlan, manifest: &PermissionManifest) -> ModuleApproval {
        ModuleApproval::bind(Approval::Allow, manifest, plan)
    }

    #[test]
    fn deny_without_approval_leaves_the_adapter_uncalled() {
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let held = manifest(false);
        let start = plan(false);
        let bound = ModuleApproval::bind(Approval::Deny, &held, &start);
        let err = start_checked(&bound, &held, false, &start, &mut spy, &mut audit, "owner")
            .expect_err("deny");
        assert_eq!(err, ModuleGateError::OwnerDenied);
        assert_eq!(spy.start_calls, 0);
        assert_eq!(audit.rows[0].action(), "module-deny");
    }

    #[test]
    fn network_needs_the_manifest_and_offline_off() {
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let start = plan(true);
        let held = manifest(false);
        let err = start_checked(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            &mut audit,
            "owner",
        )
        .expect_err("manifest");
        assert_eq!(err, ModuleGateError::NotInManifest);
        let held = manifest(true);
        let err = start_checked(
            &allow(&start, &held),
            &held,
            true,
            &start,
            &mut spy,
            &mut audit,
            "owner",
        )
        .expect_err("offline");
        assert_eq!(err, ModuleGateError::OfflineOnly);
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn allow_calls_the_adapter_after_the_check() {
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let held = manifest(false);
        let start = plan(false);
        let err = start_checked(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            &mut audit,
            "owner",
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
    fn image_name_allowlist_rejects_flag_injection() {
        let digest = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert!(LocalImage::parse("-echo", digest).is_err());
        assert!(LocalImage::parse("meldi echo", digest).is_err());
        assert!(LocalImage::parse("meldi\techo", digest).is_err());
        assert!(LocalImage::parse("meldi:echo", digest).is_err());
        LocalImage::parse("meldi-echo", digest).expect("name");
    }

    #[test]
    fn a_host_home_scratch_is_refused() {
        assert_eq!(
            crate::container::check_scratch_host("/home/owner").expect_err("home"),
            "host home"
        );
    }

    #[test]
    fn a_runtime_missing_from_the_manifest_is_refused() {
        let mut held = manifest(false);
        held.sandbox_backends = vec!["docker".to_string()];
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let start = plan(false);
        let err = start_checked(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            &mut audit,
            "owner",
        )
        .expect_err("backend");
        assert_eq!(err, ModuleGateError::NotInManifest);
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_shell_method_needs_the_shell_grant() {
        let err = check_method_permission(&manifest(false), "shell.run").expect_err("shell");
        assert_eq!(err, ModuleGateError::NotInManifest);
        check_method_permission(&manifest(false), "echo").expect("echo");
        let err = check_method_permission(&manifest(false), "other").expect_err("allowlist");
        assert_eq!(err, ModuleGateError::NotInManifest);
    }

    #[test]
    fn allow_must_match_the_bound_digest_and_plan() {
        let held = manifest(false);
        let start = plan(false);
        let other = plan(true);
        let bound = allow(&start, &held);
        assert_eq!(
            check_bound_start(&bound, &held, false, &other).expect_err("mismatch"),
            ModuleGateError::OwnerDenied
        );
    }
}
