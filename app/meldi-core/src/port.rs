// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `SandboxPort` for one granted-path plan.
//! The core calls this trait only after the grant check passes.
//! The trait is crate-private so a caller cannot apply a plan on its own.

#[cfg(test)]
use crate::hold::PathHold;
use crate::hold::PathHoldPlan;

pub(crate) trait SandboxPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String>;
}

pub(crate) struct NopPort;

impl SandboxPort for NopPort {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct SpyPort {
    pub apply_calls: u32,
    pub last_hold: Option<PathHold>,
    pub last_args: Vec<String>,
}

#[cfg(test)]
impl SandboxPort for SpyPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        self.apply_calls += 1;
        self.last_hold = Some(plan.hold());
        self.last_args = plan.args().to_vec();
        Ok(())
    }
}
