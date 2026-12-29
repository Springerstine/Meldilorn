// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Math module contracts. ADR-0024 is ACCEPTED.
//! The module runs out of process in the container tier over JSON-RPC 2.0 stdio.
//! Option C: this PR never returns PROVED. Model text is untrusted.
//! The trusted checker lands with comparator and real Lean in a later PR.
//! Wave 0 freezes the ports and the fail-closed stubs. It does not run Lean.
//! Resource limits stay TBD until the measurement spike.
//! This module does not open a socket. It does not spawn a process.

use std::fmt;

use crate::hosted::{ready_hosted_call, HostedClientError};
use crate::profile::sha384::sha384_hex;

/// Debug text for check messages is capped and redacted.
const DEBUG_MESSAGE_MAX: usize = 256;

/// Built-in Lean axioms named by the Lean manual.
pub const ALLOWED_AXIOMS: [&str; 3] = ["propext", "Classical.choice", "Quot.sound"];

/// JSON-RPC method: the host starts one goal in the math module.
pub const MATH_START_METHOD: &str = "math.start";

/// JSON-RPC method: the module asks the host for one model answer.
/// DA-P53-3 fills module-to-host routing. Wave 0 names the method only.
pub const MATH_MODEL_METHOD: &str = "math.model";

/// Hash name for goals, candidates, and proof-log entries.
pub const PROOF_HASH: &str = "SHA-384";

/// One check verdict. Only `Proved` counts as proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofVerdict {
    Proved,
    NotProved,
    Timeout,
    Error,
}

/// Fail-closed errors for the math module ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofError {
    Stub,
    NotProved,
    NetworkAtCheck,
    Sorry,
    BadAxiom,
    StatementMismatch,
    PinMismatch,
    ComparatorRequired,
    Hosted(HostedClientError),
    Timeout,
    OutOfMemory,
    Unsupported,
    /// PROVED stays off until comparator and real Lean land.
    VerifierDisabled,
}

/// Why this PR never returns PROVED. A code change is the only way back on.
pub const VERIFIER_DISABLED_REASON: &str = "trusted checker lands with comparator + real Lean";

/// One candidate the checker receives. The text is untrusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckCandidate {
    pub goal: String,
    pub source: String,
}

/// One check record. Wave 0 does not fill Lean output.
#[derive(Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub verdict: ProofVerdict,
    pub goal_hash: String,
    pub candidate_hash: String,
    pub exit_status: i32,
    pub messages: String,
    pub axioms: Vec<String>,
    pub has_sorry: bool,
    pub lean_toolchain: String,
    pub mathlib_commit: String,
    pub image_digest: String,
    pub comparator_paranoid: bool,
    /// True when Lean printed an axiom report for the trusted target name.
    pub axiom_report: bool,
}

impl fmt::Debug for CheckResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CheckResult")
            .field("verdict", &self.verdict)
            .field("goal_hash", &self.goal_hash)
            .field("candidate_hash", &self.candidate_hash)
            .field("exit_status", &self.exit_status)
            .field("messages", &redact_debug_messages(&self.messages))
            .field("axioms", &self.axioms)
            .field("has_sorry", &self.has_sorry)
            .field("lean_toolchain", &self.lean_toolchain)
            .field("mathlib_commit", &self.mathlib_commit)
            .field("image_digest", &self.image_digest)
            .field("comparator_paranoid", &self.comparator_paranoid)
            .field("axiom_report", &self.axiom_report)
            .finish()
    }
}

fn redact_debug_messages(messages: &str) -> String {
    let mut text = messages.to_string();
    for needle in [
        "sk-",
        "api_key",
        "apikey",
        "hosted_key",
        "-----begin",
        "authorization:",
        "bearer ",
        "password",
        "secret",
        "token=",
    ] {
        let lower = text.to_ascii_lowercase();
        if let Some(at) = lower.find(needle) {
            text.replace_range(at.., "[redacted]");
            break;
        }
    }
    if text.len() > DEBUG_MESSAGE_MAX {
        truncate_utf8(&mut text, DEBUG_MESSAGE_MAX);
        text.push_str("...");
    }
    text
}

/// Cut `text` to at most `max` bytes on a UTF-8 char boundary.
pub(crate) fn truncate_utf8(text: &mut String, max: usize) {
    if text.len() <= max {
        return;
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
}

/// Resource limits for one check. Values stay TBD until the measurement spike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProofLimits {
    pub cpu: Option<u32>,
    pub ram_bytes: Option<u64>,
    pub process_count: Option<u32>,
    pub disk_bytes: Option<u64>,
    pub wall_secs: Option<u64>,
}

impl ProofLimits {
    /// Wave 0 records no measured values.
    pub const TBD: Self = Self {
        cpu: None,
        ram_bytes: None,
        process_count: None,
        disk_bytes: None,
        wall_secs: None,
    };
}

/// SHA-384 hex of UTF-8 text. ADR-0023 allows SHA-384.
pub fn proof_hash_hex(text: &str) -> String {
    sha384_hex(text.as_bytes())
}

/// The Lean checker adapter implements this port.
pub trait ProofCheckerPort {
    fn check(&mut self, candidate: &CheckCandidate) -> Result<CheckResult, ProofError>;
}

/// The module-owned proof store implements this port.
pub trait ProofStorePort {
    fn save_attempt(&mut self, goal_hash: &str, record: &CheckResult) -> Result<(), ProofError>;
    fn load_attempts(&self, goal_hash: &str) -> Result<Vec<CheckResult>, ProofError>;
}

/// One append-only proof-log entry. Content lives in files named by hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofLogEntry {
    pub content_hash: String,
    pub prev_hash: String,
    pub kind: String,
}

/// The append-only proof log implements this port.
pub trait ProofLogPort {
    fn append(&mut self, entry: &ProofLogEntry) -> Result<(), ProofError>;

    /// Hash of the last accepted entry, or the genesis hash.
    fn head_hash(&self) -> Result<String, ProofError> {
        Ok(proof_hash_hex(""))
    }

    /// Store content next to the hash chain. ADR-0024 section 7.2.
    /// The default hashes the text and writes no file.
    fn store_content(&mut self, content: &str) -> Result<String, ProofError> {
        Ok(proof_hash_hex(content))
    }
}

/// Wave 0 checker stub. A later worker fills the Lean CLI batch path.
pub struct StubProofChecker;

impl ProofCheckerPort for StubProofChecker {
    fn check(&mut self, _candidate: &CheckCandidate) -> Result<CheckResult, ProofError> {
        Err(ProofError::Stub)
    }
}

/// Wave 0 store stub.
pub struct StubProofStore;

impl ProofStorePort for StubProofStore {
    fn save_attempt(&mut self, _goal_hash: &str, _record: &CheckResult) -> Result<(), ProofError> {
        Err(ProofError::Stub)
    }

    fn load_attempts(&self, _goal_hash: &str) -> Result<Vec<CheckResult>, ProofError> {
        Err(ProofError::Stub)
    }
}

/// Wave 0 log stub.
pub struct StubProofLog;

impl ProofLogPort for StubProofLog {
    fn append(&mut self, _entry: &ProofLogEntry) -> Result<(), ProofError> {
        Err(ProofError::Stub)
    }

    fn head_hash(&self) -> Result<String, ProofError> {
        Err(ProofError::Stub)
    }
}

/// A result is PROVED only when every ADR-0024 section 6 check holds.
/// `published_or_relied_on` requires `comparator --paranoid`.
pub fn accept_proved(
    asked_goal: &str,
    checked_goal: &str,
    result: &CheckResult,
    pins_match: bool,
    published_or_relied_on: bool,
) -> Result<(), ProofError> {
    if result.verdict == ProofVerdict::Timeout {
        return Err(ProofError::Timeout);
    }
    if result.verdict != ProofVerdict::Proved {
        return Err(ProofError::NotProved);
    }
    if result.has_sorry || result.axioms.iter().any(|axiom| axiom == "sorryAx") {
        return Err(ProofError::Sorry);
    }
    if result
        .axioms
        .iter()
        .any(|axiom| axiom == "Lean.trustCompiler")
    {
        return Err(ProofError::BadAxiom);
    }
    if result
        .axioms
        .iter()
        .any(|axiom| !ALLOWED_AXIOMS.contains(&axiom.as_str()))
    {
        return Err(ProofError::BadAxiom);
    }
    if !result.axiom_report {
        return Err(ProofError::NotProved);
    }
    if asked_goal != checked_goal || result.goal_hash != proof_hash_hex(asked_goal) {
        return Err(ProofError::StatementMismatch);
    }
    if !pins_match {
        return Err(ProofError::PinMismatch);
    }
    if published_or_relied_on && !result.comparator_paranoid {
        return Err(ProofError::ComparatorRequired);
    }
    Ok(())
}

/// A math-module hosted model call uses the existing offline gate, then the PQ gate.
pub fn ready_math_hosted_call(
    offline_only: bool,
    tls13: bool,
    group: Option<&str>,
) -> Result<(), ProofError> {
    ready_hosted_call(offline_only, tls13, group).map_err(ProofError::Hosted)
}

/// Check-time network is refused. Build-time fetch is a later worker path.
pub fn refuse_check_network(network_enabled: bool) -> Result<(), ProofError> {
    if network_enabled {
        Err(ProofError::NetworkAtCheck)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosted::REQUIRED_KX_GROUP;

    fn proved_result(goal: &str) -> CheckResult {
        CheckResult {
            verdict: ProofVerdict::Proved,
            goal_hash: proof_hash_hex(goal),
            candidate_hash: proof_hash_hex("candidate"),
            exit_status: 0,
            messages: String::new(),
            axioms: vec!["propext".to_string()],
            has_sorry: false,
            lean_toolchain: "leanprover/lean4:pinned".to_string(),
            mathlib_commit: "pinned".to_string(),
            image_digest: "sha256:00".to_string(),
            comparator_paranoid: true,
            axiom_report: true,
        }
    }

    #[test]
    fn stubs_fail_closed() {
        let candidate = CheckCandidate {
            goal: "True".to_string(),
            source: "theorem t : True := trivial".to_string(),
        };
        assert_eq!(StubProofChecker.check(&candidate), Err(ProofError::Stub));
        assert_eq!(
            StubProofStore.save_attempt("00", &proved_result("True")),
            Err(ProofError::Stub)
        );
        assert_eq!(
            StubProofLog.append(&ProofLogEntry {
                content_hash: proof_hash_hex("x"),
                prev_hash: proof_hash_hex(""),
                kind: "check".to_string(),
            }),
            Err(ProofError::Stub)
        );
    }

    #[test]
    fn sorry_is_not_proved() {
        let mut result = proved_result("True");
        result.has_sorry = true;
        assert_eq!(
            accept_proved("True", "True", &result, true, false),
            Err(ProofError::Sorry)
        );
        result.has_sorry = false;
        result.axioms.push("sorryAx".to_string());
        assert_eq!(
            accept_proved("True", "True", &result, true, false),
            Err(ProofError::Sorry)
        );
    }

    #[test]
    fn timeout_is_not_proved() {
        let mut result = proved_result("True");
        result.verdict = ProofVerdict::Timeout;
        assert_eq!(
            accept_proved("True", "True", &result, true, false),
            Err(ProofError::Timeout)
        );
    }

    #[test]
    fn published_result_needs_comparator_paranoid() {
        let mut result = proved_result("True");
        result.comparator_paranoid = false;
        assert_eq!(
            accept_proved("True", "True", &result, true, true),
            Err(ProofError::ComparatorRequired)
        );
        result.comparator_paranoid = true;
        assert_eq!(accept_proved("True", "True", &result, true, true), Ok(()));
    }

    #[test]
    fn hosted_call_without_required_group_is_refused() {
        assert_eq!(
            ready_math_hosted_call(false, true, Some("X25519")),
            Err(ProofError::Hosted(HostedClientError::ClassicalFallback))
        );
        assert_eq!(
            ready_math_hosted_call(false, true, Some(REQUIRED_KX_GROUP)),
            Ok(())
        );
    }

    #[test]
    fn offline_only_profile_makes_no_hosted_call() {
        assert_eq!(
            ready_math_hosted_call(true, true, Some(REQUIRED_KX_GROUP)),
            Err(ProofError::Hosted(HostedClientError::OfflineOnly))
        );
    }

    #[test]
    fn check_time_network_fails_closed() {
        assert_eq!(refuse_check_network(true), Err(ProofError::NetworkAtCheck));
        assert_eq!(refuse_check_network(false), Ok(()));
    }

    #[test]
    fn limits_stay_tbd() {
        assert_eq!(ProofLimits::TBD.wall_secs, None);
        assert_eq!(PROOF_HASH, "SHA-384");
    }
}
