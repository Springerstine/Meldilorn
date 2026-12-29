// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Module-owned proof store stub. ADR-0024 accepts D2.
//! The fill uses files plus SQLite in the container work folder.
//! Wave 0 does not open a database.

use crate::proof::{CheckResult, ProofError, ProofStorePort};

/// Store stub. A later worker fills the module-owned store.
pub struct ModuleProofStore;

impl ProofStorePort for ModuleProofStore {
    fn save_attempt(&mut self, _goal_hash: &str, _record: &CheckResult) -> Result<(), ProofError> {
        Err(ProofError::Stub)
    }

    fn load_attempts(&self, _goal_hash: &str) -> Result<Vec<CheckResult>, ProofError> {
        Err(ProofError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::{proof_hash_hex, ProofVerdict};

    #[test]
    fn store_stub_fails_closed() {
        let record = CheckResult {
            verdict: ProofVerdict::NotProved,
            goal_hash: proof_hash_hex("True"),
            candidate_hash: proof_hash_hex(""),
            exit_status: 1,
            messages: String::new(),
            axioms: Vec::new(),
            has_sorry: false,
            lean_toolchain: String::new(),
            mathlib_commit: String::new(),
            image_digest: String::new(),
            comparator_paranoid: false,
        };
        assert_eq!(
            ModuleProofStore.save_attempt(&record.goal_hash, &record),
            Err(ProofError::Stub)
        );
        assert_eq!(
            ModuleProofStore.load_attempts(&record.goal_hash),
            Err(ProofError::Stub)
        );
    }
}
