// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container adapter for one granted file.
//! Runtime argv belongs in this adapter, not in the grant check.
//! No checked-fd handoff exists. This adapter emits no mount.
//! Wave 0 start and stop stay stubs. W-A fills Podman and Docker spawn.
//! It does not listen. It does not open a socket.
//! It does not implement crypto.

use crate::hold::{HoldError, PathHoldPlan};
use crate::module_gate::ModuleStartPlan;
use crate::port::{NopPort, SandboxPort};

pub(crate) struct ContainerAdapter;

impl SandboxPort for ContainerAdapter {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        let _ = (plan, container_runtime_argv());
        Err("no handoff".to_string())
    }

    fn start_module(&mut self, plan: &ModuleStartPlan) -> Result<(), String> {
        let _ = plan;
        Err("stub".to_string())
    }

    fn stop_module(&mut self) -> Result<(), String> {
        Err("stub".to_string())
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
