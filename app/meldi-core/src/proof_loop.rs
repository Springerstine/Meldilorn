// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Proof-loop controller stub. ADR-0024 keeps the loop in the math module.
//! The host routes calls and checks grants. Wave 0 does not run the loop.
//! Budgets stay TBD until the measurement spike.

use crate::proof::ProofError;

/// One loop stop reason. Budget numbers stay TBD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofLoopStop {
    Proved,
    BudgetSpent,
    RepeatedError,
    OwnerStopped,
    Stub,
}

/// Wave 0 loop stub. A later worker fills the container-side loop.
pub fn run_proof_loop_stub() -> Result<ProofLoopStop, ProofError> {
    Err(ProofError::Stub)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_loop_stub_fails_closed() {
        assert_eq!(run_proof_loop_stub(), Err(ProofError::Stub));
    }
}
