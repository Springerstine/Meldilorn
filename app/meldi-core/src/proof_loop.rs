// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Proof-loop controller. ADR-0024 keeps the loop in the math module.
//! The host routes calls and checks grants. The model text is untrusted.
//! Option C: this PR never marks PROVED. A later PR adds comparator kernel replay.
//! Budgets stay TBD until the measurement spike. The caller supplies them.
//! This crate does not spawn a process.

use crate::proof::{
    accept_proved, proof_hash_hex, CheckCandidate, CheckResult, ProofCheckerPort, ProofError,
    ProofLogEntry, ProofLogPort, ProofStorePort, ProofVerdict, VERIFIER_DISABLED_REASON,
};
use crate::proof_check::fresh_batch_verdict;

/// One loop stop reason. Budget numbers stay TBD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofLoopStop {
    Proved,
    BudgetSpent,
    RepeatedError,
    OwnerStopped,
    Stub,
}

/// Caller-supplied loop budget. Wave 0 records no measured defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProofLoopBudget {
    pub steps: Option<u32>,
    pub repeat_limit: Option<u32>,
}

impl ProofLoopBudget {
    /// No measured values. A run with these fields fails closed.
    pub const TBD: Self = Self {
        steps: None,
        repeat_limit: None,
    };
}

/// The model proposes one candidate. The text is untrusted.
pub trait ProofModelPort {
    fn propose(&mut self, goal: &str, prior_errors: &str) -> Result<String, ProofError>;
}

/// Owner stop flag. The loop reads it. It does not spawn a watcher.
pub trait OwnerStopPort {
    fn owner_stopped(&self) -> bool;
}

/// Ports and flags for one loop run. Budget numbers stay TBD until the caller sets them.
pub struct ProofLoopCall<'a> {
    pub goal: &'a str,
    pub budget: ProofLoopBudget,
    pub published_or_relied_on: bool,
    pub checker: &'a mut dyn ProofCheckerPort,
    pub model: &'a mut dyn ProofModelPort,
    pub store: &'a mut dyn ProofStorePort,
    pub log: &'a mut dyn ProofLogPort,
    pub owner: &'a dyn OwnerStopPort,
}

/// Result of one filled loop run.
pub type ProofLoopResult = Result<(ProofLoopStop, Option<CheckResult>), ProofError>;

/// Wave 0 loop stub. The freeze re-export stays. The filled loop is `run_proof_loop`.
/// The integrator must re-export `run_proof_loop` from `lib.rs`.
pub fn run_proof_loop_stub() -> Result<ProofLoopStop, ProofError> {
    let _filled: fn(ProofLoopCall<'_>) -> ProofLoopResult = run_proof_loop;
    let _ = _filled;
    let _ = ProofLoopBudget::TBD;
    Err(ProofError::Stub)
}

/// Run the module-side proof loop. The final verdict is a fresh batch check.
pub fn run_proof_loop(call: ProofLoopCall<'_>) -> ProofLoopResult {
    let ProofLoopCall {
        goal,
        budget,
        published_or_relied_on,
        checker,
        model,
        store,
        log,
        owner,
    } = call;
    let Some(step_budget) = budget.steps else {
        return Err(ProofError::Stub);
    };

    let goal_hash = proof_hash_hex(goal);
    append_log(log, "goal", goal)?;

    let mut prior_errors = String::new();
    let mut last_error = String::new();
    let mut repeat_count = 0_u32;
    let mut last_result = None;

    for _ in 0..step_budget {
        if owner.owner_stopped() {
            append_log(log, "owner_stop", "owner-stop")?;
            return Ok((ProofLoopStop::OwnerStopped, last_result));
        }

        let source = model.propose(goal, &prior_errors)?;
        let candidate_hash = proof_hash_hex(&source);
        append_log(log, "model", &source)?;

        if failed_attempt_seen(store, &goal_hash, &candidate_hash)? {
            prior_errors = "repeated candidate".to_string();
            continue;
        }

        let candidate = CheckCandidate {
            goal: goal.to_string(),
            source,
        };
        let mut result = fresh_batch_verdict(checker, &candidate)?;
        downgrade_proved(&mut result);
        store.save_attempt(&goal_hash, &result)?;
        append_log(log, "check", &result.messages)?;

        if result.verdict == ProofVerdict::Timeout {
            last_result = Some(result);
            return Ok((ProofLoopStop::BudgetSpent, last_result));
        }

        if loop_pins_bad(&result) {
            return Err(ProofError::PinMismatch);
        }
        let checked_goal = crate::proof_check::checked_statement(&candidate.source);
        let pins_match = !loop_pins_bad(&result);
        // Option C: never stop as PROVED. No flag, env, or request field turns it on.
        let _ = (
            accept_proved(
                goal,
                &checked_goal,
                &result,
                pins_match,
                published_or_relied_on,
            ),
            ProofLoopStop::Proved,
        );

        if result.messages == last_error && !result.messages.is_empty() {
            repeat_count = repeat_count.saturating_add(1);
        } else {
            last_error = result.messages.clone();
            repeat_count = 1;
        }
        if let Some(limit) = budget.repeat_limit {
            if repeat_count >= limit {
                last_result = Some(result);
                append_log(log, "repeated_error", "repeat")?;
                return Ok((ProofLoopStop::RepeatedError, last_result));
            }
        }

        prior_errors = result.messages.clone();
        last_result = Some(result);
        if let Some(stored) = last_result.as_mut() {
            downgrade_proved(stored);
        }
    }

    append_log(log, "budget", "budget")?;
    Ok((ProofLoopStop::BudgetSpent, last_result))
}

fn downgrade_proved(result: &mut CheckResult) {
    if result.verdict != ProofVerdict::Proved {
        return;
    }
    result.verdict = ProofVerdict::NotProved;
    if !result.messages.contains(VERIFIER_DISABLED_REASON) {
        if !result.messages.is_empty() && !result.messages.ends_with('\n') {
            result.messages.push('\n');
        }
        result.messages.push_str(VERIFIER_DISABLED_REASON);
    }
}

fn loop_pins_bad(result: &CheckResult) -> bool {
    result.lean_toolchain.trim().is_empty()
        || result.mathlib_commit.trim().is_empty()
        || !loop_digest_ok(&result.image_digest)
}

fn loop_digest_ok(digest: &str) -> bool {
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn append_log(log: &mut dyn ProofLogPort, kind: &str, content: &str) -> Result<(), ProofError> {
    let content_hash = log.store_content(content)?;
    let prev_hash = log.head_hash()?;
    log.append(&ProofLogEntry {
        content_hash,
        prev_hash,
        kind: kind.to_string(),
    })
}

fn failed_attempt_seen(
    store: &dyn ProofStorePort,
    goal_hash: &str,
    candidate_hash: &str,
) -> Result<bool, ProofError> {
    let attempts = store.load_attempts(goal_hash)?;
    Ok(attempts.iter().any(|record| {
        record.candidate_hash == candidate_hash && record.verdict != ProofVerdict::Proved
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::{proof_hash_hex, CheckResult, ProofVerdict};
    use std::cell::Cell;

    struct ScriptedModel {
        answers: Vec<String>,
    }

    impl ProofModelPort for ScriptedModel {
        fn propose(&mut self, _goal: &str, _prior_errors: &str) -> Result<String, ProofError> {
            if self.answers.is_empty() {
                return Err(ProofError::NotProved);
            }
            Ok(self.answers.remove(0))
        }
    }

    struct ScriptedChecker {
        results: Vec<CheckResult>,
        calls: Cell<u32>,
    }

    impl ProofCheckerPort for ScriptedChecker {
        fn check(&mut self, candidate: &CheckCandidate) -> Result<CheckResult, ProofError> {
            self.calls.set(self.calls.get() + 1);
            if self.results.is_empty() {
                return Err(ProofError::NotProved);
            }
            let mut result = self.results.remove(0);
            result.goal_hash = proof_hash_hex(&candidate.goal);
            result.candidate_hash = proof_hash_hex(&candidate.source);
            Ok(result)
        }
    }

    struct MemoryStore {
        rows: Vec<(String, CheckResult)>,
    }

    impl ProofStorePort for MemoryStore {
        fn save_attempt(
            &mut self,
            goal_hash: &str,
            record: &CheckResult,
        ) -> Result<(), ProofError> {
            self.rows.push((goal_hash.to_string(), record.clone()));
            Ok(())
        }

        fn load_attempts(&self, goal_hash: &str) -> Result<Vec<CheckResult>, ProofError> {
            Ok(self
                .rows
                .iter()
                .filter(|(hash, _)| hash == goal_hash)
                .map(|(_, record)| record.clone())
                .collect())
        }
    }

    struct MemoryLog {
        kinds: Vec<String>,
    }

    impl ProofLogPort for MemoryLog {
        fn append(&mut self, entry: &ProofLogEntry) -> Result<(), ProofError> {
            self.kinds.push(entry.kind.clone());
            Ok(())
        }
    }

    struct StopFlag {
        stop: Cell<bool>,
    }

    impl OwnerStopPort for StopFlag {
        fn owner_stopped(&self) -> bool {
            self.stop.get()
        }
    }

    fn proved(goal: &str, source: &str) -> CheckResult {
        CheckResult {
            verdict: ProofVerdict::Proved,
            goal_hash: proof_hash_hex(goal),
            candidate_hash: proof_hash_hex(source),
            exit_status: 0,
            messages: String::new(),
            axioms: vec!["propext".to_string()],
            has_sorry: false,
            lean_toolchain: "leanprover/lean4:pinned".to_string(),
            mathlib_commit: "pinned".to_string(),
            image_digest: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_string(),
            comparator_paranoid: true,
            axiom_report: true,
        }
    }

    fn failed(goal: &str, source: &str, messages: &str) -> CheckResult {
        let mut result = proved(goal, source);
        result.verdict = ProofVerdict::NotProved;
        result.exit_status = 1;
        result.messages = messages.to_string();
        result
    }

    fn budget(steps: u32) -> ProofLoopBudget {
        ProofLoopBudget {
            steps: Some(steps),
            repeat_limit: Some(2),
        }
    }

    #[test]
    fn proof_loop_stub_fails_closed() {
        assert_eq!(run_proof_loop_stub(), Err(ProofError::Stub));
    }

    #[test]
    fn tbd_budget_fails_closed() {
        let mut checker = ScriptedChecker {
            results: Vec::new(),
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: Vec::new(),
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        assert_eq!(
            run_proof_loop(ProofLoopCall {
                goal: "True",
                budget: ProofLoopBudget::TBD,
                published_or_relied_on: false,
                checker: &mut checker,
                model: &mut model,
                store: &mut store,
                log: &mut log,
                owner: &owner,
            }),
            Err(ProofError::Stub)
        );
    }

    #[test]
    fn fresh_check_cannot_mark_proved() {
        let source = "theorem t : True := trivial";
        let mut checker = ScriptedChecker {
            results: vec![proved("True", source)],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, result) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(1),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_ne!(stop, ProofLoopStop::Proved);
        assert_eq!(stop, ProofLoopStop::BudgetSpent);
        assert_eq!(checker.calls.get(), 1);
        let record = result.expect("record");
        assert_eq!(record.verdict, ProofVerdict::NotProved);
        assert!(record
            .messages
            .contains(crate::proof::VERIFIER_DISABLED_REASON));
        assert_eq!(store.rows[0].1.verdict, ProofVerdict::NotProved);
        assert!(log.kinds.iter().any(|kind| kind == "check"));
        assert!(!log.kinds.iter().any(|kind| kind == "proved"));
    }

    #[test]
    fn loop_downgrades_a_custom_checker_proved_before_store() {
        let source = "theorem t : True := trivial";
        let mut checker = ScriptedChecker {
            results: vec![proved("True", source)],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, result) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(1),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_ne!(stop, ProofLoopStop::Proved);
        assert_eq!(result.expect("record").verdict, ProofVerdict::NotProved);
        assert_eq!(store.rows.len(), 1);
        assert_eq!(store.rows[0].1.verdict, ProofVerdict::NotProved);
    }

    #[test]
    fn loop_rejects_a_malformed_pin() {
        let source = "theorem t : True := trivial";
        let mut bad = proved("True", source);
        bad.image_digest = "sha256:aa".to_string();
        let mut checker = ScriptedChecker {
            results: vec![bad],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        assert_eq!(
            run_proof_loop(ProofLoopCall {
                goal: "True",
                budget: budget(1),
                published_or_relied_on: false,
                checker: &mut checker,
                model: &mut model,
                store: &mut store,
                log: &mut log,
                owner: &owner,
            }),
            Err(ProofError::PinMismatch)
        );
    }

    #[test]
    fn sorry_result_is_not_proved() {
        let source = "theorem t : True := sorry";
        let mut bad = proved("True", source);
        bad.has_sorry = true;
        bad.axioms.push("sorryAx".to_string());
        let mut checker = ScriptedChecker {
            results: vec![bad],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, _) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(1),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_eq!(stop, ProofLoopStop::BudgetSpent);
    }

    #[test]
    fn timeout_is_not_proved() {
        let source = "theorem t : True := trivial";
        let mut timed = proved("True", source);
        timed.verdict = ProofVerdict::Timeout;
        let mut checker = ScriptedChecker {
            results: vec![timed],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, result) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(3),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_eq!(stop, ProofLoopStop::BudgetSpent);
        assert_eq!(result.expect("record").verdict, ProofVerdict::Timeout);
    }

    #[test]
    fn repeated_error_stops_the_loop() {
        let source_a = "theorem t : True := by skip";
        let source_b = "theorem t : True := by skip -- again";
        let mut checker = ScriptedChecker {
            results: vec![
                failed("True", source_a, "error: unsolved"),
                failed("True", source_b, "error: unsolved"),
            ],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source_a.to_string(), source_b.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, _) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(4),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_eq!(stop, ProofLoopStop::RepeatedError);
    }

    #[test]
    fn owner_stop_ends_the_loop() {
        let mut checker = ScriptedChecker {
            results: Vec::new(),
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec!["theorem t : True := trivial".to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(true),
        };
        let (stop, _) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(3),
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_eq!(stop, ProofLoopStop::OwnerStopped);
        assert_eq!(checker.calls.get(), 0);
    }

    #[test]
    fn published_result_needs_comparator_paranoid() {
        let source = "theorem t : True := trivial";
        let mut result = proved("True", source);
        result.comparator_paranoid = false;
        let mut checker = ScriptedChecker {
            results: vec![result],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = MemoryLog { kinds: Vec::new() };
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, _) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: budget(1),
            published_or_relied_on: true,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_ne!(stop, ProofLoopStop::Proved);
    }

    #[cfg(unix)]
    #[test]
    fn loop_chains_on_the_real_hash_chain_log() {
        use crate::proof_log::HashChainProofLog;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-loop-chain-{nanos}"));
        let source_a = "theorem t : True := by skip";
        let source_b = "theorem t : True := by skip -- again";
        let mut checker = ScriptedChecker {
            results: vec![
                failed("True", source_a, "error: unsolved"),
                failed("True", source_b, "error: other"),
            ],
            calls: Cell::new(0),
        };
        let mut model = ScriptedModel {
            answers: vec![source_a.to_string(), source_b.to_string()],
        };
        let mut store = MemoryStore { rows: Vec::new() };
        let mut log = HashChainProofLog::open(&root).expect("log");
        let owner = StopFlag {
            stop: Cell::new(false),
        };
        let (stop, _) = run_proof_loop(ProofLoopCall {
            goal: "True",
            budget: ProofLoopBudget {
                steps: Some(2),
                repeat_limit: Some(9),
            },
            published_or_relied_on: false,
            checker: &mut checker,
            model: &mut model,
            store: &mut store,
            log: &mut log,
            owner: &owner,
        })
        .expect("loop");
        assert_eq!(stop, ProofLoopStop::BudgetSpent);
        let text = std::fs::read_to_string(root.join("chain.log")).expect("chain");
        let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
        assert!(lines.len() >= 3, "{text}");
        let reopened = HashChainProofLog::open(&root).expect("reopen");
        assert_eq!(reopened.head_hash(), log.head_hash());
        let _ = std::fs::remove_dir_all(&root);
    }
}
