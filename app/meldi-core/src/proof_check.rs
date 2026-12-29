// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Lean CLI batch checker stub. ADR-0024 accepts C1.
//! A fresh `lake env lean` run gives the final verdict. Wave 0 does not spawn Lean.
//! Check time has no network. A later worker fills this file.

use crate::proof::{CheckCandidate, CheckResult, ProofCheckerPort, ProofError};

/// Batch checker stub. The fill lives with the later math worker.
pub struct LeanBatchChecker;

impl ProofCheckerPort for LeanBatchChecker {
    fn check(&mut self, _candidate: &CheckCandidate) -> Result<CheckResult, ProofError> {
        Err(ProofError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lean_batch_stub_fails_closed() {
        let candidate = CheckCandidate {
            goal: "True".to_string(),
            source: String::new(),
        };
        assert_eq!(LeanBatchChecker.check(&candidate), Err(ProofError::Stub));
    }
}
