// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Podman adapter stub. ADR-0008 ships Podman and Docker.
//! Wave 0 does not spawn Podman. W-A fills this adapter.
//! Escape tests for Podman are required before this adapter ships.
//! The core checks the permission list before it calls this adapter.

use crate::hold::PathHoldPlan;
use crate::module_gate::ModuleStartPlan;
use crate::port::SandboxPort;

pub(crate) struct PodmanAdapter;

impl SandboxPort for PodmanAdapter {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Err("stub".to_string())
    }

    fn start_module(&mut self, plan: &ModuleStartPlan) -> Result<(), String> {
        let _ = (
            plan.runtime().as_str(),
            plan.image().name(),
            plan.image().digest(),
            plan.image().reference(),
            plan.network(),
            plan.scratch_host(),
            podman_image_ref(plan.image().name(), plan.image().digest()),
            crate::container::frozen_isolation_flags(),
        );
        Err("stub".to_string())
    }

    fn stop_module(&mut self) -> Result<(), String> {
        Err("stub".to_string())
    }
}

/// Local image reference. The digest pin is required. This stub builds no argv.
pub(crate) fn podman_image_ref(name: &str, digest: &str) -> Result<String, String> {
    crate::module_gate::local_image_ref(name, digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hold::plan_granted_path;
    use crate::hold::SandboxTier;
    use crate::module_gate::{ContainerRuntime, LocalImage, ModuleStartPlan};

    #[test]
    fn podman_start_stub_fails_closed() {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        let plan = ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "/tmp/scratch")
            .expect("plan");
        let mut adapter = PodmanAdapter;
        assert_eq!(adapter.start_module(&plan).expect_err("stub"), "stub");
        assert_eq!(adapter.stop_module().expect_err("stub"), "stub");
        let path = plan_granted_path(SandboxTier::Container, "/granted/ok.txt", "/granted/ok.txt")
            .expect("path");
        assert_eq!(adapter.apply_granted_path(&path).expect_err("stub"), "stub");
    }
}
