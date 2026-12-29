// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Append-only proof log stub. ADR-0024 requires a SHA-384 hash chain.
//! Wave 0 does not write a log file. Signing stays later and, if added,
//! is hybrid Ed25519 plus ML-DSA-65.

use crate::proof::{ProofError, ProofLogEntry, ProofLogPort};

/// Log stub. A later worker fills the hash chain.
pub struct HashChainProofLog;

impl ProofLogPort for HashChainProofLog {
    fn append(&mut self, _entry: &ProofLogEntry) -> Result<(), ProofError> {
        Err(ProofError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::proof_hash_hex;

    #[test]
    fn log_stub_fails_closed() {
        let entry = ProofLogEntry {
            content_hash: proof_hash_hex("goal"),
            prev_hash: proof_hash_hex(""),
            kind: "goal".to_string(),
        };
        assert_eq!(HashChainProofLog.append(&entry), Err(ProofError::Stub));
    }
}
