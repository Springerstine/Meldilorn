// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container adapter for one granted file.
//! Runtime argv belongs in this adapter, not in `meldi-core`.
//! No checked-fd handoff exists. This adapter emits no mount.
//! It does not spawn a runtime.
//! It does not listen. It does not open a socket.
//! It does not implement crypto.

use crate::hold::{HoldError, PathHoldPlan};
use crate::port::SandboxPort;

pub(crate) struct ContainerAdapter;

impl SandboxPort for ContainerAdapter {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        let _ = (plan, container_runtime_argv());
        Err("no handoff".to_string())
    }
}

/// Build container runtime argv.
/// No handoff exists, so this function returns no argv and no mount.
pub(crate) fn container_runtime_argv() -> Result<Vec<String>, HoldError> {
    Err(HoldError::NoHandoff)
}
