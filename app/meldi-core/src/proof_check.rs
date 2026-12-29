// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Lean CLI batch checker. ADR-0024 accepts C1.
//! A check writes one file, runs one Lean batch command, and reads the exit
//! code and messages. There is no REPL. The final verdict is a fresh batch run.
//! Check time has no network. Resource limits stay TBD.
//! This crate does not spawn a process. The container module supplies the runner.

use std::path::{Path, PathBuf};

use crate::proof::{
    accept_proved, proof_hash_hex, refuse_check_network, CheckCandidate, CheckResult,
    ProofCheckerPort, ProofError, ProofLimits, ProofVerdict,
};
use crate::proof_fs::{self, PROOF_FILE_MAX};

/// C1 batch program. ADR-0024 names `lake env lean`.
pub const LAKE_PROGRAM: &str = "lake";

/// Lean file written for one batch check.
pub const CANDIDATE_FILE: &str = "Candidate.lean";

/// Trusted challenge file for `comparator --paranoid`.
pub const CHALLENGE_FILE: &str = "Challenge.lean";

/// Lean file that asks Lean to elaborate the asked statement.
pub const STATEMENT_FILE: &str = "Statement.lean";

/// Goal text may hold this many bytes. Matches the JSON-RPC line cap.
pub const GOAL_MAX: usize = 4096;

/// Candidate source may hold this many bytes.
pub const SOURCE_MAX: usize = 65536;

/// One finished batch command. The runner fills this. The checker does not spawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchOutput {
    pub exit_status: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub out_of_memory: bool,
}

/// Runs one CLI batch command. The math module implements this inside its container.
pub trait LeanBatchRunner {
    fn run_batch(
        &mut self,
        argv: &[String],
        work_dir: &Path,
        network_enabled: bool,
    ) -> Result<BatchOutput, ProofError>;
}

/// Pins recorded on each check. B1 pins `lean-toolchain` and the Mathlib commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckPins {
    pub lean_toolchain: String,
    pub mathlib_commit: String,
    pub image_digest: String,
}

/// Argv for one C1 Lean batch run. No REPL flag is present.
pub fn lean_batch_argv(file_name: &str) -> Vec<String> {
    vec![
        LAKE_PROGRAM.to_string(),
        "env".to_string(),
        "lean".to_string(),
        file_name.to_string(),
    ]
}

/// Argv for `comparator --paranoid`. ADR-0024 requires this for a published
/// or relied-on result. Whether the binary ships with a pin is UNVERIFIED.
pub fn comparator_paranoid_argv(challenge: &str, solution: &str) -> Vec<String> {
    vec![
        "comparator".to_string(),
        "--paranoid".to_string(),
        challenge.to_string(),
        solution.to_string(),
    ]
}

/// Batch checker. Wave 0 left a stub. This fill keeps the type name.
pub struct LeanBatchChecker {
    work_dir: PathBuf,
    pins: CheckPins,
    expected_pins: CheckPins,
    network_enabled: bool,
    published_or_relied_on: bool,
    limits: ProofLimits,
    runner: Option<Box<dyn LeanBatchRunner>>,
}

impl LeanBatchChecker {
    /// Unwired checker. `check` fails closed until the integrator attaches a runner.
    pub fn new() -> Self {
        Self {
            work_dir: PathBuf::new(),
            pins: CheckPins {
                lean_toolchain: String::new(),
                mathlib_commit: String::new(),
                image_digest: String::new(),
            },
            expected_pins: CheckPins {
                lean_toolchain: String::new(),
                mathlib_commit: String::new(),
                image_digest: String::new(),
            },
            network_enabled: false,
            published_or_relied_on: false,
            limits: ProofLimits::TBD,
            runner: None,
        }
    }

    /// Attach the container work folder, pins, and batch runner.
    pub fn with_runner(
        work_dir: PathBuf,
        pins: CheckPins,
        expected_pins: CheckPins,
        published_or_relied_on: bool,
        runner: Box<dyn LeanBatchRunner>,
    ) -> Self {
        Self {
            work_dir,
            pins,
            expected_pins,
            network_enabled: false,
            published_or_relied_on,
            limits: ProofLimits::TBD,
            runner: Some(runner),
        }
    }

    /// Test and integrator seam. Check-time network still fails closed.
    pub fn set_network_enabled(&mut self, network_enabled: bool) {
        self.network_enabled = network_enabled;
    }

    pub fn limits(&self) -> ProofLimits {
        self.limits
    }
}

impl Default for LeanBatchChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl ProofCheckerPort for LeanBatchChecker {
    fn check(&mut self, candidate: &CheckCandidate) -> Result<CheckResult, ProofError> {
        refuse_check_network(self.network_enabled)?;
        if self.runner.is_none() || self.work_dir.as_os_str().is_empty() {
            return Err(ProofError::Stub);
        }
        if pins_are_blank(&self.pins) || pins_are_blank(&self.expected_pins) {
            return Err(ProofError::PinMismatch);
        }
        if candidate.goal.len() > GOAL_MAX || candidate.source.len() > SOURCE_MAX {
            return Err(ProofError::NotProved);
        }

        proof_fs::ensure_private_dir(&self.work_dir)?;
        let candidate_path = self.work_dir.join(CANDIDATE_FILE);
        let written = file_for_batch(&candidate.source);
        proof_fs::replace_private(&candidate_path, written.as_bytes())?;
        let challenge_path = self.work_dir.join(CHALLENGE_FILE);
        proof_fs::replace_private(
            &challenge_path,
            challenge_source(&candidate.goal).as_bytes(),
        )?;

        let lean_argv = lean_batch_argv(CANDIDATE_FILE);
        let lean_out = {
            let runner = self.runner.as_mut().ok_or(ProofError::Stub)?;
            runner.run_batch(&lean_argv, &self.work_dir, false)?
        };
        if messages_need_download(&lean_out) {
            return Err(ProofError::NetworkAtCheck);
        }
        if lean_out.timed_out {
            return timeout_result(candidate, &self.pins, &lean_out);
        }
        if lean_out.out_of_memory {
            return Err(ProofError::OutOfMemory);
        }

        let mut messages = join_messages(&lean_out);
        let mut exit_status = lean_out.exit_status;
        let target = theorem_name(&candidate.source);
        let report = target
            .as_deref()
            .and_then(|name| parse_axiom_report(&messages, name));
        let axiom_report = report.is_some();
        let axioms = report.unwrap_or_default();

        let mut statement_ok = false;
        if lean_out.exit_status == 0 && !messages_have_error(&messages) {
            if let Some(name) = target.as_deref() {
                let statement_path = self.work_dir.join(STATEMENT_FILE);
                let statement = statement_source(&candidate.source, &candidate.goal, name);
                proof_fs::replace_private(&statement_path, statement.as_bytes())?;
                let stmt_argv = lean_batch_argv(STATEMENT_FILE);
                let stmt_out = {
                    let runner = self.runner.as_mut().ok_or(ProofError::Stub)?;
                    runner.run_batch(&stmt_argv, &self.work_dir, false)?
                };
                if messages_need_download(&stmt_out) {
                    return Err(ProofError::NetworkAtCheck);
                }
                if stmt_out.timed_out {
                    return timeout_result(candidate, &self.pins, &stmt_out);
                }
                if stmt_out.out_of_memory {
                    return Err(ProofError::OutOfMemory);
                }
                statement_ok =
                    stmt_out.exit_status == 0 && !messages_have_error(&join_messages(&stmt_out));
                messages = format!("{messages}\n{}", join_messages(&stmt_out));
                if stmt_out.exit_status != 0 {
                    exit_status = stmt_out.exit_status;
                }
            }
        }

        let mut comparator_paranoid = false;
        if self.published_or_relied_on && statement_ok {
            let cmp_argv = comparator_paranoid_argv(CHALLENGE_FILE, CANDIDATE_FILE);
            let cmp_out = {
                let runner = self.runner.as_mut().ok_or(ProofError::Stub)?;
                runner.run_batch(&cmp_argv, &self.work_dir, false)?
            };
            if messages_need_download(&cmp_out) {
                return Err(ProofError::NetworkAtCheck);
            }
            if cmp_out.timed_out {
                return timeout_result(candidate, &self.pins, &cmp_out);
            }
            if cmp_out.out_of_memory {
                return Err(ProofError::OutOfMemory);
            }
            comparator_paranoid = cmp_out.exit_status == 0;
            messages = format!("{messages}\n{}", join_messages(&cmp_out));
            if cmp_out.exit_status != 0 {
                exit_status = cmp_out.exit_status;
            }
        }

        if messages.len() > PROOF_FILE_MAX {
            messages.truncate(PROOF_FILE_MAX);
        }
        let has_sorry = source_has_sorry(&candidate.source) || messages_have_sorry(&messages);
        let checked_goal = checked_statement(&candidate.source);
        let pins_match = self.pins == self.expected_pins;
        let lean_ok = lean_out.exit_status == 0
            && !messages_have_error(&join_messages(&lean_out))
            && statement_ok
            && axiom_report;

        let mut result = CheckResult {
            verdict: ProofVerdict::NotProved,
            goal_hash: proof_hash_hex(&candidate.goal),
            candidate_hash: proof_hash_hex(&candidate.source),
            exit_status,
            messages,
            axioms,
            has_sorry,
            lean_toolchain: self.pins.lean_toolchain.clone(),
            mathlib_commit: self.pins.mathlib_commit.clone(),
            image_digest: self.pins.image_digest.clone(),
            comparator_paranoid,
            axiom_report,
        };

        if lean_ok {
            result.verdict = ProofVerdict::Proved;
            match accept_proved(
                &candidate.goal,
                &checked_goal,
                &result,
                pins_match,
                self.published_or_relied_on,
            ) {
                Ok(()) => {}
                Err(ProofError::Timeout) => {
                    result.verdict = ProofVerdict::Timeout;
                }
                Err(_) => {
                    result.verdict = ProofVerdict::NotProved;
                }
            }
        }

        Ok(result)
    }
}

/// Fresh C1 run. Search methods never replace this verdict.
pub fn fresh_batch_verdict(
    checker: &mut dyn ProofCheckerPort,
    candidate: &CheckCandidate,
) -> Result<CheckResult, ProofError> {
    checker.check(candidate)
}

fn pins_are_blank(pins: &CheckPins) -> bool {
    pins.lean_toolchain.is_empty() || pins.mathlib_commit.is_empty() || pins.image_digest.is_empty()
}

fn file_for_batch(source: &str) -> String {
    let mut text = strip_print_axioms(source);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if let Some(name) = theorem_name(source) {
        text.push_str("#print axioms ");
        text.push_str(&name);
        text.push('\n');
    }
    text
}

fn strip_print_axioms(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("#print axioms"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn statement_source(source: &str, goal: &str, name: &str) -> String {
    let mut text = strip_print_axioms(source);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("example : (");
    text.push_str(goal);
    text.push_str(") := ");
    text.push_str(name);
    text.push('\n');
    text
}

fn challenge_source(goal: &str) -> String {
    format!("theorem challenge : {goal} := by\n  sorry\n")
}

fn join_messages(output: &BatchOutput) -> String {
    let mut messages = output.stdout.clone();
    if !output.stderr.is_empty() {
        if !messages.is_empty() && !messages.ends_with('\n') {
            messages.push('\n');
        }
        messages.push_str(&output.stderr);
    }
    messages
}

fn timeout_result(
    candidate: &CheckCandidate,
    pins: &CheckPins,
    output: &BatchOutput,
) -> Result<CheckResult, ProofError> {
    Ok(CheckResult {
        verdict: ProofVerdict::Timeout,
        goal_hash: proof_hash_hex(&candidate.goal),
        candidate_hash: proof_hash_hex(&candidate.source),
        exit_status: output.exit_status,
        messages: join_messages(output),
        axioms: Vec::new(),
        has_sorry: source_has_sorry(&candidate.source),
        lean_toolchain: pins.lean_toolchain.clone(),
        mathlib_commit: pins.mathlib_commit.clone(),
        image_digest: pins.image_digest.clone(),
        comparator_paranoid: false,
        axiom_report: false,
    })
}

fn messages_need_download(output: &BatchOutput) -> bool {
    let text = join_messages(output).to_ascii_lowercase();
    text.contains("download")
        || text.contains("network is unreachable")
        || text.contains("failed to fetch")
        || text.contains("could not resolve host")
}

fn messages_have_error(messages: &str) -> bool {
    messages.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains("error:") || lower.contains("uncaught exception")
    })
}

fn messages_have_sorry(messages: &str) -> bool {
    messages.contains("sorryAx") || messages.contains("declaration uses 'sorry'")
}

/// True when the source uses `sorry` as a Lean token.
pub fn source_has_sorry(source: &str) -> bool {
    source_tokens(source).any(|token| token == "sorry" || token == "sorryAx")
}

fn source_tokens(source: &str) -> impl Iterator<Item = &str> {
    source.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
}

/// Theorem or lemma name from the candidate source.
pub fn theorem_name(source: &str) -> Option<String> {
    for line in source.lines() {
        let trimmed = line.trim();
        let rest = trimmed
            .strip_prefix("theorem ")
            .or_else(|| trimmed.strip_prefix("lemma "));
        if let Some(rest) = rest {
            let name = rest
                .split(|c: char| c.is_whitespace() || c == ':' || c == '(' || c == '{')
                .next()
                .unwrap_or("");
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// Statement Lean checked. Compare the whole statement to the asked goal.
pub fn checked_statement(source: &str) -> String {
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let rest = trimmed
            .strip_prefix("theorem ")
            .or_else(|| trimmed.strip_prefix("lemma "));
        let Some(rest) = rest else {
            continue;
        };
        let mut head = rest.to_string();
        while !head.contains(':') {
            let Some(next) = lines.next() else {
                return String::new();
            };
            head.push(' ');
            head.push_str(next.trim());
        }
        let Some((_, after)) = head.split_once(':') else {
            return String::new();
        };
        let mut stmt = after.to_string();
        while !stmt.contains(":=") {
            let Some(next) = lines.next() else {
                break;
            };
            stmt.push(' ');
            stmt.push_str(next.trim());
        }
        let stmt = stmt.split(":=").next().unwrap_or("").trim();
        if !stmt.is_empty() {
            return stmt.to_string();
        }
    }
    String::new()
}

/// Axiom report for one trusted target name. Missing or empty is `None`.
pub fn parse_axiom_report(messages: &str, name: &str) -> Option<Vec<String>> {
    if messages.trim().is_empty() {
        return None;
    }
    let quoted = if name.is_empty() {
        String::new()
    } else {
        format!("'{name}'")
    };
    for line in messages.lines() {
        let trimmed = line.trim();
        if !quoted.is_empty() && !trimmed.contains(&quoted) {
            continue;
        }
        if trimmed.contains("does not depend on any axioms") {
            return Some(Vec::new());
        }
        let Some((_, rest)) = trimmed.split_once("axioms:") else {
            continue;
        };
        let mut axioms = Vec::new();
        let list = rest.trim().trim_start_matches('[').trim_end_matches(']');
        for part in list.split(',') {
            let axiom = part.trim().trim_matches('\'').trim_matches('"');
            if !axiom.is_empty() {
                push_unique(&mut axioms, axiom);
            }
        }
        return Some(axioms);
    }
    None
}

fn push_unique(axioms: &mut Vec<String>, name: &str) {
    if !axioms.iter().any(|seen| seen == name) {
        axioms.push(name.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::ProofCheckerPort;
    use std::fs;
    use std::sync::{Arc, Mutex};

    fn pins() -> CheckPins {
        CheckPins {
            lean_toolchain: "leanprover/lean4:pinned".to_string(),
            mathlib_commit: "pinned".to_string(),
            image_digest: "sha256:00".to_string(),
        }
    }

    fn work_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "meldi-w4b-{}-{}-{}",
            tag,
            std::process::id(),
            proof_hash_hex(tag)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    struct FakeRunner {
        outputs: Vec<BatchOutput>,
        calls: Arc<Mutex<Vec<Vec<String>>>>,
        saw_network: Arc<Mutex<bool>>,
        wrote_file: Arc<Mutex<bool>>,
    }

    impl LeanBatchRunner for FakeRunner {
        fn run_batch(
            &mut self,
            argv: &[String],
            work_dir: &Path,
            network_enabled: bool,
        ) -> Result<BatchOutput, ProofError> {
            if network_enabled {
                return Err(ProofError::NetworkAtCheck);
            }
            *self.saw_network.lock().expect("lock") = network_enabled;
            *self.wrote_file.lock().expect("lock") = work_dir.join(CANDIDATE_FILE).is_file();
            self.calls.lock().expect("lock").push(argv.to_vec());
            if self.outputs.is_empty() {
                return Err(ProofError::NotProved);
            }
            Ok(self.outputs.remove(0))
        }
    }

    fn ok_output(axioms_line: &str) -> BatchOutput {
        BatchOutput {
            exit_status: 0,
            stdout: axioms_line.to_string(),
            stderr: String::new(),
            timed_out: false,
            out_of_memory: false,
        }
    }

    fn proved_outputs() -> Vec<BatchOutput> {
        vec![
            ok_output("'t' does not depend on any axioms"),
            ok_output("statement ok"),
        ]
    }

    fn candidate() -> CheckCandidate {
        CheckCandidate {
            goal: "True".to_string(),
            source: "theorem t : True := trivial".to_string(),
        }
    }

    type CallLog = Arc<Mutex<Vec<Vec<String>>>>;
    type Flag = Arc<Mutex<bool>>;

    fn checker_with(
        dir: PathBuf,
        published: bool,
        outputs: Vec<BatchOutput>,
    ) -> (LeanBatchChecker, CallLog, Flag) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let wrote = Arc::new(Mutex::new(false));
        let runner = FakeRunner {
            outputs,
            calls: Arc::clone(&calls),
            saw_network: Arc::new(Mutex::new(true)),
            wrote_file: Arc::clone(&wrote),
        };
        let checker =
            LeanBatchChecker::with_runner(dir, pins(), pins(), published, Box::new(runner));
        (checker, calls, wrote)
    }

    #[test]
    fn lean_batch_stub_fails_closed() {
        let mut checker = LeanBatchChecker::new();
        assert_eq!(checker.check(&candidate()), Err(ProofError::Stub));
    }

    #[test]
    fn check_time_network_fails_closed() {
        let dir = work_dir("net");
        let (mut checker, _, _) = checker_with(dir, false, vec![ok_output("")]);
        checker.set_network_enabled(true);
        assert_eq!(checker.check(&candidate()), Err(ProofError::NetworkAtCheck));
    }

    #[test]
    fn writes_file_runs_lake_env_lean_and_reads_exit() {
        let dir = work_dir("c1");
        let (mut checker, calls, wrote) = checker_with(dir.clone(), false, proved_outputs());
        let result = checker.check(&candidate()).expect("check");
        assert!(*wrote.lock().expect("lock"));
        assert_eq!(
            calls.lock().expect("lock").as_slice(),
            &[
                lean_batch_argv(CANDIDATE_FILE),
                lean_batch_argv(STATEMENT_FILE)
            ]
        );
        assert_eq!(result.exit_status, 0);
        assert_eq!(result.verdict, ProofVerdict::Proved);
        assert!(dir.join(CANDIDATE_FILE).is_file());
        let written = fs::read_to_string(dir.join(CANDIDATE_FILE)).expect("read");
        assert!(written.contains("theorem t : True := trivial"));
        assert!(written.contains("#print axioms t"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sorry_is_not_proved() {
        let dir = work_dir("sorry");
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            false,
            vec![
                ok_output("'t' depends on axioms: [sorryAx]"),
                ok_output("statement ok"),
            ],
        );
        let mut cand = candidate();
        cand.source = "theorem t : True := sorry".to_string();
        let result = checker.check(&cand).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(result.has_sorry);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeout_is_not_proved() {
        let dir = work_dir("timeout");
        let timeout = BatchOutput {
            exit_status: 124,
            stdout: String::new(),
            stderr: "timeout".to_string(),
            timed_out: true,
            out_of_memory: false,
        };
        let (mut checker, _, _) = checker_with(dir.clone(), false, vec![timeout]);
        let result = checker.check(&candidate()).expect("check");
        assert_eq!(result.verdict, ProofVerdict::Timeout);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn published_result_runs_comparator_paranoid() {
        let dir = work_dir("cmp");
        let (mut checker, calls, _) = checker_with(
            dir.clone(),
            true,
            vec![
                ok_output("'t' does not depend on any axioms"),
                ok_output("statement ok"),
                ok_output("comparator ok"),
            ],
        );
        let result = checker.check(&candidate()).expect("check");
        let seen = calls.lock().expect("lock").clone();
        assert_eq!(seen.len(), 3);
        assert_eq!(
            seen[2],
            comparator_paranoid_argv(CHALLENGE_FILE, CANDIDATE_FILE)
        );
        assert!(result.comparator_paranoid);
        assert_eq!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn published_result_without_comparator_is_not_proved() {
        let dir = work_dir("nocmp");
        let fail = BatchOutput {
            exit_status: 1,
            stdout: String::new(),
            stderr: "comparator failed".to_string(),
            timed_out: false,
            out_of_memory: false,
        };
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            true,
            vec![
                ok_output("'t' does not depend on any axioms"),
                ok_output("statement ok"),
                fail,
            ],
        );
        let result = checker.check(&candidate()).expect("check");
        assert!(!result.comparator_paranoid);
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn statement_mismatch_is_not_proved() {
        let dir = work_dir("stmt");
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            false,
            vec![
                ok_output("'t' does not depend on any axioms"),
                BatchOutput {
                    exit_status: 1,
                    stdout: String::new(),
                    stderr: "error: type mismatch".to_string(),
                    timed_out: false,
                    out_of_memory: false,
                },
            ],
        );
        let cand = CheckCandidate {
            goal: "False".to_string(),
            source: "theorem t : True := trivial".to_string(),
        };
        let result = checker.check(&cand).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pin_mismatch_fails_closed() {
        let dir = work_dir("pin");
        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = FakeRunner {
            outputs: proved_outputs(),
            calls,
            saw_network: Arc::new(Mutex::new(true)),
            wrote_file: Arc::new(Mutex::new(false)),
        };
        let mut other = pins();
        other.mathlib_commit = "other".to_string();
        let mut checker =
            LeanBatchChecker::with_runner(dir.clone(), pins(), other, false, Box::new(runner));
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_axiom_is_not_proved() {
        let dir = work_dir("ax");
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            false,
            vec![
                ok_output("'t' depends on axioms: [Lean.trustCompiler]"),
                ok_output("statement ok"),
            ],
        );
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_message_fails_closed() {
        let dir = work_dir("dl");
        let download = BatchOutput {
            exit_status: 1,
            stdout: String::new(),
            stderr: "failed to fetch Mathlib".to_string(),
            timed_out: false,
            out_of_memory: false,
        };
        let (mut checker, _, _) = checker_with(dir.clone(), false, vec![download]);
        assert_eq!(checker.check(&candidate()), Err(ProofError::NetworkAtCheck));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limits_stay_tbd() {
        let checker = LeanBatchChecker::new();
        assert_eq!(checker.limits(), ProofLimits::TBD);
        assert_eq!(checker.limits().wall_secs, None);
    }

    #[test]
    fn argv_is_batch_not_repl() {
        let argv = lean_batch_argv(CANDIDATE_FILE);
        assert_eq!(argv, ["lake", "env", "lean", CANDIDATE_FILE]);
        assert!(!argv.iter().any(|part| part.contains("repl")));
    }

    #[test]
    fn parse_axioms_reads_print_axioms_line() {
        let axioms = parse_axiom_report(
            "'t' depends on axioms: [propext, Classical.choice, Quot.sound]",
            "t",
        )
        .expect("report");
        assert_eq!(axioms, ["propext", "Classical.choice", "Quot.sound"]);
        assert_eq!(
            parse_axiom_report("'t' does not depend on any axioms", "t"),
            Some(Vec::new())
        );
        assert_eq!(parse_axiom_report("", "t"), None);
        assert_eq!(
            parse_axiom_report("'other' does not depend on any axioms", "t"),
            None
        );
    }

    #[test]
    fn missing_axiom_report_is_not_proved() {
        let dir = work_dir("noreport");
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            false,
            vec![ok_output(""), ok_output("statement ok")],
        );
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(!result.axiom_report);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn candidate_print_axioms_does_not_skip_our_print() {
        let dir = work_dir("reprint");
        let (mut checker, _, _) = checker_with(dir.clone(), false, proved_outputs());
        let mut cand = candidate();
        cand.source = "theorem t : True := trivial\n#print axioms other".to_string();
        let result = checker.check(&cand).expect("check");
        let written = fs::read_to_string(dir.join(CANDIDATE_FILE)).expect("read");
        assert!(written.contains("#print axioms t"));
        assert!(!written.contains("#print axioms other"));
        assert_eq!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn whole_statement_across_lines_is_compared() {
        let source = "theorem t :\n  True :=\n  trivial";
        assert_eq!(checked_statement(source), "True");
        let dir = work_dir("multi");
        let (mut checker, _, _) = checker_with(dir.clone(), false, proved_outputs());
        let cand = CheckCandidate {
            goal: "True".to_string(),
            source: source.to_string(),
        };
        let result = checker.check(&cand).expect("check");
        assert_eq!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fresh_batch_verdict_calls_check() {
        let dir = work_dir("fresh");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let result = fresh_batch_verdict(&mut checker, &candidate()).expect("check");
        assert_eq!(result.verdict, ProofVerdict::Proved);
        assert_eq!(calls.lock().expect("lock").len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
