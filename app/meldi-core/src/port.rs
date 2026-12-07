// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `SandboxPort` for one granted-path plan.
//! The core calls this trait only after the grant check passes.

use crate::hold::{PathHold, PathHoldPlan};

pub trait SandboxPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String>;
}

#[derive(Debug, Default)]
pub struct SpyPort {
    pub apply_calls: u32,
    pub last_hold: Option<PathHold>,
    pub last_args: Vec<String>,
}

impl SandboxPort for SpyPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        self.apply_calls += 1;
        self.last_hold = Some(plan.hold());
        self.last_args = plan.args().to_vec();
        Ok(())
    }
}
