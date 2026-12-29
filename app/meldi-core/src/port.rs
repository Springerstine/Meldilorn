// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `SandboxPort` for one granted-path plan and one module start.
//! The core calls this trait only after the grant check passes.
//! The adapter crate implements this trait. The shell wires the adapter.
//! The adapter must not replace the core permission check.

use std::io::{Read, Write};

#[cfg(test)]
use crate::hold::PathHold;
use crate::hold::PathHoldPlan;
use crate::module_gate::ModuleStartPlan;

/// Stdin and stdout of one started module. A missing pipe fails closed.
pub type ModuleStdioPipes = (Box<dyn Read + Send>, Box<dyn Write + Send>);

/// Proof that the core permission check passed.
/// Only this crate can create the token. An adapter cannot start without it.
pub struct CheckedStart {
    plan: ModuleStartPlan,
}

impl CheckedStart {
    pub(crate) fn issue(plan: &ModuleStartPlan) -> Self {
        Self { plan: plan.clone() }
    }

    pub fn plan(&self) -> &ModuleStartPlan {
        &self.plan
    }
}

pub trait SandboxPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String>;

    /// Start one module after the core check. The token is required.
    /// A stub fails closed. The return value is the session generation.
    fn start_module(&mut self, start: &CheckedStart) -> Result<u64, String>;

    /// Attach stdin and stdout of the started module. A missing pipe fails closed.
    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String>;

    /// Stop the module that matches this generation. A stub fails closed.
    /// A stale generation must not stop the current module.
    fn stop_module(&mut self, generation: u64) -> Result<(), String>;
}

pub(crate) struct NopPort;

impl SandboxPort for NopPort {
    fn apply_granted_path(&mut self, _plan: &PathHoldPlan) -> Result<(), String> {
        Ok(())
    }

    fn start_module(&mut self, _start: &CheckedStart) -> Result<u64, String> {
        Err("stub".to_string())
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        Err("no stdio".to_string())
    }

    fn stop_module(&mut self, _generation: u64) -> Result<(), String> {
        Err("stub".to_string())
    }
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct SpyPort {
    pub apply_calls: u32,
    pub start_calls: u32,
    pub stop_calls: u32,
    pub last_hold: Option<PathHold>,
    pub last_args: Vec<String>,
    pub last_token_module: Option<String>,
}

#[cfg(test)]
impl SandboxPort for SpyPort {
    fn apply_granted_path(&mut self, plan: &PathHoldPlan) -> Result<(), String> {
        self.apply_calls += 1;
        self.last_hold = Some(plan.hold());
        self.last_args = plan.args().to_vec();
        Ok(())
    }

    fn start_module(&mut self, start: &CheckedStart) -> Result<u64, String> {
        self.start_calls += 1;
        self.last_token_module = Some(start.plan().module_id().to_string());
        Err("stub".to_string())
    }

    fn attach_stdio(&mut self) -> Result<ModuleStdioPipes, String> {
        Err("no stdio".to_string())
    }

    fn stop_module(&mut self, _generation: u64) -> Result<(), String> {
        self.stop_calls += 1;
        Err("stub".to_string())
    }
}
