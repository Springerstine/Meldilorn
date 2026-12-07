// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `SandboxPort` sketch. The product adapter is not this crate.

use crate::core::Grant;
use crate::manifest::Manifest;
use crate::report::TierReport;

pub trait SandboxPort {
    fn name(&self) -> &'static str;
    fn apply(&mut self, grant: &Grant) -> Result<(), String>;
    fn start(&mut self, manifest: &Manifest) -> Result<TierReport, String>;
}

#[derive(Debug, Default)]
pub struct SpyPort {
    pub apply_calls: u32,
    pub start_calls: u32,
}

impl SandboxPort for SpyPort {
    fn name(&self) -> &'static str {
        "spy"
    }

    fn apply(&mut self, _grant: &Grant) -> Result<(), String> {
        self.apply_calls += 1;
        Ok(())
    }

    fn start(&mut self, _manifest: &Manifest) -> Result<TierReport, String> {
        self.start_calls += 1;
        Ok(TierReport::not_run("spy"))
    }
}
