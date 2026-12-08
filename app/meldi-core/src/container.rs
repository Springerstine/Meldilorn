// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container adapter for one granted file.
//! The volume source is the checked fd. An example is `/proc/self/fd/N`.
//! `apply_granted_path` re-checks that fd path in the same call.
//! This adapter does not spawn a runtime.
//! It does not listen. It does not open a socket.
//! It does not implement crypto.

use crate::hold::{self, PathHold, PathHoldPlan, SandboxTier};
use crate::port::SandboxPort;

pub(crate) struct ContainerAdapter;

impl SandboxPort for ContainerAdapter {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        if plan.tier() != SandboxTier::Container || plan.hold() != PathHold::ReadOnly {
            return Err("adapter refused".to_string());
        }
        let Some(source) = hold::volume_source(plan.args()) else {
            return Err("checked fd missing".to_string());
        };
        if !hold::is_checked_fd_path(source) {
            return Err("checked fd missing".to_string());
        }
        hold::fd_path_matches_host(source, plan.host_file())
            .map_err(|_| "checked fd mismatch".to_string())?;
        Ok(())
    }
}
