// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Lean CLI batch checker. ADR-0024 accepts C1.
//! Option C: this checker never returns PROVED. The trusted checker lands
//! with comparator and real Lean in a later PR.
//! The custom harness is known unsound: it shares a process with untrusted
//! code, can initialize IO, can lose to name shadowing, and the denylist has
//! gaps. It cannot reach the verdict. Comparator replaces it.
//! Check time has no network. Resource limits stay TBD.
//! This crate does not spawn a process.

use std::path::{Path, PathBuf};

use crate::proof::{
    proof_hash_hex, refuse_check_network, truncate_utf8, CheckCandidate, CheckResult,
    ProofCheckerPort, ProofError, ProofLimits, ProofVerdict, VERIFIER_DISABLED_REASON,
};
use crate::proof_fs::{self, PROOF_FILE_MAX};

/// C1 batch program. ADR-0024 names `lake env lean`.
pub const LAKE_PROGRAM: &str = "lake";

/// Lean file written for one batch check.
pub const CANDIDATE_FILE: &str = "Candidate.lean";

/// Trusted challenge file for `comparator --paranoid`.
pub const CHALLENGE_FILE: &str = "Challenge.lean";

/// Unsound harness kept only as a diagnostic. It cannot set the verdict.
pub const HARNESS_FILE: &str = "Harness.lean";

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
    /// True when stdout or stderr hit the 64 KiB capture cap.
    pub truncated: bool,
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
        if pins_are_bad(&self.pins) || pins_are_bad(&self.expected_pins) {
            return Err(ProofError::PinMismatch);
        }
        if candidate.goal.len() > GOAL_MAX || candidate.source.len() > SOURCE_MAX {
            return Err(ProofError::NotProved);
        }
        if goal_is_unsafe(&candidate.goal) {
            return Ok(not_proved_early(candidate, &self.pins, "goal rejected"));
        }
        if source_has_forbidden(&candidate.source) {
            return Ok(not_proved_early(
                candidate,
                &self.pins,
                "candidate source rejected",
            ));
        }

        proof_fs::ensure_private_dir(&self.work_dir)?;
        let candidate_path = self.work_dir.join(CANDIDATE_FILE);
        proof_fs::replace_private(
            &candidate_path,
            file_for_batch(&candidate.source).as_bytes(),
        )?;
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
        if output_untrusted(&lean_out) {
            return Ok(not_proved_from_output(candidate, &self.pins, &lean_out));
        }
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
        let mut axiom_report = false;
        let mut axioms = Vec::new();
        let mut statement_ok = false;
        let mut harness_sorry = false;

        if lean_out.exit_status == 0 && !messages_have_error(&messages) {
            if let Some(name) = target.as_deref() {
                let nonce = fresh_nonce()?;
                let verdict_name = verdict_file_name(&nonce);
                let verdict_path = self.work_dir.join(&verdict_name);
                let _ = std::fs::remove_file(&verdict_path);
                let harness_path = self.work_dir.join(HARNESS_FILE);
                let harness = harness_source(&candidate.goal, name, &nonce, &verdict_name);
                proof_fs::replace_private(&harness_path, harness.as_bytes())?;
                let harness_argv = lean_batch_argv(HARNESS_FILE);
                let harness_out = {
                    let runner = self.runner.as_mut().ok_or(ProofError::Stub)?;
                    runner.run_batch(&harness_argv, &self.work_dir, false)?
                };
                if output_untrusted(&harness_out) {
                    return Ok(not_proved_from_output(candidate, &self.pins, &harness_out));
                }
                if messages_need_download(&harness_out) {
                    return Err(ProofError::NetworkAtCheck);
                }
                if harness_out.timed_out {
                    return timeout_result(candidate, &self.pins, &harness_out);
                }
                if harness_out.out_of_memory {
                    return Err(ProofError::OutOfMemory);
                }
                messages = format!("{messages}\n{}", join_messages(&harness_out));
                if harness_out.exit_status != 0 {
                    exit_status = harness_out.exit_status;
                } else if let Some(record) = read_verdict_record(&verdict_path, &nonce, name) {
                    // Harness output is diagnostic only. It cannot set PROVED.
                    axiom_report = true;
                    axioms = record.axioms;
                    statement_ok = record.type_ok && record.fq_name == name;
                    harness_sorry = record.sorry;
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
            if output_untrusted(&cmp_out) {
                return Ok(not_proved_from_output(candidate, &self.pins, &cmp_out));
            }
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
            truncate_utf8(&mut messages, PROOF_FILE_MAX);
        }
        let has_sorry = source_has_sorry(&candidate.source)
            || messages_have_sorry(&messages)
            || harness_sorry
            || axioms.iter().any(|axiom| axiom == "sorryAx");
        let _ = (statement_ok, axiom_report, comparator_paranoid);
        if !messages.contains(VERIFIER_DISABLED_REASON) {
            if !messages.is_empty() && !messages.ends_with('\n') {
                messages.push('\n');
            }
            messages.push_str(VERIFIER_DISABLED_REASON);
        }

        Ok(CheckResult {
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
        })
    }
}

/// Fresh C1 run. Search methods never replace this verdict.
pub fn fresh_batch_verdict(
    checker: &mut dyn ProofCheckerPort,
    candidate: &CheckCandidate,
) -> Result<CheckResult, ProofError> {
    checker.check(candidate)
}

fn pins_are_bad(pins: &CheckPins) -> bool {
    pin_token_bad(&pins.lean_toolchain)
        || pin_token_bad(&pins.mathlib_commit)
        || !image_digest_ok(&pins.image_digest)
}

fn pin_token_bad(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
}

fn image_digest_ok(digest: &str) -> bool {
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn file_for_batch(source: &str) -> String {
    let mut text = source.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn challenge_source(goal: &str) -> String {
    format!("theorem challenge : {goal} := by\n  sorry\n")
}

fn verdict_file_name(nonce: &str) -> String {
    format!("verdict-{nonce}.json")
}

fn fresh_nonce() -> Result<String, ProofError> {
    #[cfg(target_arch = "wasm32")]
    {
        Err(ProofError::Unsupported)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| ProofError::NotProved)?;
        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

fn harness_source(goal: &str, name: &str, nonce: &str, verdict_name: &str) -> String {
    format!(
        "-- SPDX-License-Identifier: Apache-2.0 OR MIT\n\
         -- nonce: {nonce}\n\
         import Lean\n\
         import Candidate\n\
         \n\
         open Lean Elab Command Meta\n\
         \n\
         def meldiNonce : String := \"{nonce}\"\n\
         def meldiOut : String := \"{verdict_name}\"\n\
         def meldiName : Name := `{name}\n\
         def meldiAsked : Prop := ({goal})\n\
         \n\
         run_cmd do\n\
           let env ← getEnv\n\
           let typeOk ← liftTermElabM do\n\
             let some info := env.find? meldiName | pure false\n\
             let goalTy ← elabType (← `(meldiAsked))\n\
             let ty ← instantiateMVars info.type\n\
             isDefEq ty goalTy\n\
           let axioms ← liftCoreM <| collectAxioms meldiName\n\
           let names := axioms.toList.map toString\n\
           let sorryFlag := names.any (· == \"sorryAx\")\n\
           let axiomJson := \",\".intercalate (names.map (fun n => \"\\\"\" ++ n ++ \"\\\"\"))\n\
           let json := \"{{\\\"nonce\\\":\\\"\" ++ meldiNonce ++ \"\\\",\\\"name\\\":\\\"{name}\\\",\\\"fq_name\\\":\\\"\" ++ toString meldiName ++ \"\\\",\\\"type_ok\\\":\" ++ (if typeOk then \"true\" else \"false\") ++ \",\\\"axioms\\\":[\" ++ axiomJson ++ \"],\\\"sorry\\\":\" ++ (if sorryFlag then \"true\" else \"false\") ++ \"}}\"\n\
           IO.FS.writeFile meldiOut json\n"
    )
}

struct VerdictRecord {
    type_ok: bool,
    fq_name: String,
    axioms: Vec<String>,
    sorry: bool,
}

fn read_verdict_record(path: &Path, nonce: &str, name: &str) -> Option<VerdictRecord> {
    let text = proof_fs::read_capped_string(path, 65536).ok()?;
    parse_verdict_json(&text, nonce, name)
}

fn parse_verdict_json(text: &str, nonce: &str, name: &str) -> Option<VerdictRecord> {
    let trimmed = text.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    let got_nonce = json_string_field(trimmed, "nonce")?;
    if got_nonce != nonce {
        return None;
    }
    let got_name = json_string_field(trimmed, "name")?;
    if got_name != name {
        return None;
    }
    let fq_name = json_string_field(trimmed, "fq_name")?;
    let type_ok = json_bool_field(trimmed, "type_ok")?;
    let sorry = json_bool_field(trimmed, "sorry")?;
    let axioms = json_string_array_field(trimmed, "axioms")?;
    Some(VerdictRecord {
        type_ok,
        fq_name,
        axioms,
        sorry,
    })
}

fn json_string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn json_bool_field(text: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\":");
    let start = text.find(&needle)? + needle.len();
    let rest = text[start..].trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_string_array_field(text: &str, key: &str) -> Option<Vec<String>> {
    let needle = format!("\"{key}\":[");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find(']')?;
    let inner = rest[..end].trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for part in inner.split(',') {
        let item = part.trim().trim_matches('"');
        if item.is_empty() {
            return None;
        }
        out.push(item.to_string());
    }
    Some(out)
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

fn output_untrusted(output: &BatchOutput) -> bool {
    output.truncated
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

fn not_proved_early(candidate: &CheckCandidate, pins: &CheckPins, messages: &str) -> CheckResult {
    CheckResult {
        verdict: ProofVerdict::NotProved,
        goal_hash: proof_hash_hex(&candidate.goal),
        candidate_hash: proof_hash_hex(&candidate.source),
        exit_status: 1,
        messages: format!("{messages}\n{VERIFIER_DISABLED_REASON}"),
        axioms: Vec::new(),
        has_sorry: source_has_sorry(&candidate.source),
        lean_toolchain: pins.lean_toolchain.clone(),
        mathlib_commit: pins.mathlib_commit.clone(),
        image_digest: pins.image_digest.clone(),
        comparator_paranoid: false,
        axiom_report: false,
    }
}

fn not_proved_from_output(
    candidate: &CheckCandidate,
    pins: &CheckPins,
    output: &BatchOutput,
) -> CheckResult {
    let mut result = not_proved_early(candidate, pins, &join_messages(output));
    result.exit_status = output.exit_status;
    result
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
    source_tokens(&strip_comments_and_strings(source))
        .any(|token| token == "sorry" || token == "sorryAx")
}

fn source_tokens(source: &str) -> impl Iterator<Item = &str> {
    source.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
}

/// Strip Lean comments and strings. Forbidden-token checks use this text.
/// Walks `chars()`, so a multi-byte scalar is never split.
pub fn strip_comments_and_strings(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '-' {
            i += 2;
            let mut depth = 1;
            while i + 1 < chars.len() && depth > 0 {
                if chars[i] == '/' && chars[i + 1] == '-' {
                    depth += 1;
                    i += 2;
                    continue;
                }
                if chars[i] == '-' && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                    continue;
                }
                i += 1;
            }
            out.push(' ');
            continue;
        }
        if chars[i] == '"' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push(' ');
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn source_has_forbidden(source: &str) -> bool {
    let stripped = strip_comments_and_strings(source);
    let lower = stripped.to_ascii_lowercase();
    if lower.contains("#eval")
        || lower.contains("@[implemented_by")
        || lower.contains("@[extern")
        || lower.contains("@[csimp")
        || lower.contains("macro_rules")
    {
        return true;
    }
    let forbidden = source_tokens(&stripped).any(|token| {
        matches!(
            token,
            "axiom"
                | "unsafe"
                | "macro"
                | "syntax"
                | "elab"
                | "set_option"
                | "run_cmd"
                | "run_tac"
                | "native_decide"
                | "implemented_by"
                | "extern"
                | "csimp"
        )
    });
    forbidden
}

fn goal_is_unsafe(goal: &str) -> bool {
    goal.contains('\n')
        || goal.contains('\r')
        || goal.contains("--")
        || goal.contains("/-")
        || goal.contains('#')
}

/// Theorem or lemma name from the candidate source. Comments are ignored.
pub fn theorem_name(source: &str) -> Option<String> {
    let stripped = strip_comments_and_strings(source);
    let decl = find_decl(&stripped)?;
    Some(decl.name)
}

/// Statement Lean checked. Comments are ignored. Binders are not the statement.
pub fn checked_statement(source: &str) -> String {
    let stripped = strip_comments_and_strings(source);
    find_decl(&stripped)
        .map(|decl| decl.statement)
        .unwrap_or_default()
}

struct Decl {
    name: String,
    statement: String,
}

fn find_decl(stripped: &str) -> Option<Decl> {
    let bytes = stripped.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &stripped[i..];
        let kind = if rest.starts_with("theorem ") {
            Some("theorem ")
        } else if rest.starts_with("lemma ") {
            Some("lemma ")
        } else {
            None
        };
        if let Some(prefix) = kind {
            if i == 0 || !is_ident_char(bytes[i - 1] as char) {
                let after = i + prefix.len();
                return parse_decl_at(stripped, after);
            }
        }
        i += 1;
    }
    None
}

fn parse_decl_at(stripped: &str, start: usize) -> Option<Decl> {
    let bytes = stripped.as_bytes();
    let mut i = skip_ws(bytes, start);
    let name_start = i;
    while i < bytes.len() && is_ident_char(bytes[i] as char) {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = stripped[name_start..i].to_string();
    i = skip_binders(bytes, i)?;
    i = skip_ws(bytes, i);
    if i >= bytes.len() || bytes[i] != b':' {
        return None;
    }
    i += 1;
    let stmt_start = skip_ws(bytes, i);
    let stmt_end = find_assign(bytes, stmt_start)?;
    let statement = stripped[stmt_start..stmt_end].trim().to_string();
    if statement.is_empty() {
        return None;
    }
    Some(Decl { name, statement })
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn skip_binders(bytes: &[u8], mut i: usize) -> Option<usize> {
    loop {
        i = skip_ws(bytes, i);
        if i >= bytes.len() {
            return Some(i);
        }
        let open = bytes[i];
        let close = match open {
            b'(' => b')',
            b'{' => b'}',
            b'[' => b']',
            _ => return Some(i),
        };
        i += 1;
        let mut depth = 1;
        while i < bytes.len() && depth > 0 {
            if bytes[i] == open {
                depth += 1;
            } else if bytes[i] == close {
                depth -= 1;
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
    }
}

fn find_assign(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut depth = 0_i32;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'(' | b'{' | b'[' => depth += 1,
            b')' | b'}' | b']' => depth -= 1,
            b':' if depth == 0 && bytes[i + 1] == b'=' => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// Old stdout parser. Tests keep it. The verdict path does not call this.
#[cfg(test)]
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
            if !axiom.is_empty() && !axioms.iter().any(|seen| seen == axiom) {
                axioms.push(axiom.to_string());
            }
        }
        return Some(axioms);
    }
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::proof::ProofCheckerPort;
    use std::fs;
    use std::sync::{Arc, Mutex};

    fn pins() -> CheckPins {
        CheckPins {
            lean_toolchain: "leanprover/lean4:pinned".to_string(),
            mathlib_commit: "pinned".to_string(),
            image_digest: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_string(),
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
        axioms: Vec<String>,
        type_ok: bool,
        write_verdict: bool,
        wrong_nonce: bool,
        sorry: bool,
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
            if argv.iter().any(|part| part == HARNESS_FILE) && self.write_verdict {
                write_fake_verdict(
                    work_dir,
                    &self.axioms,
                    self.type_ok,
                    self.sorry,
                    self.wrong_nonce,
                );
            }
            if self.outputs.is_empty() {
                return Err(ProofError::NotProved);
            }
            Ok(self.outputs.remove(0))
        }
    }

    fn write_fake_verdict(
        work_dir: &Path,
        axioms: &[String],
        type_ok: bool,
        sorry: bool,
        wrong_nonce: bool,
    ) {
        let harness = fs::read_to_string(work_dir.join(HARNESS_FILE)).expect("harness");
        let nonce = harness
            .lines()
            .find_map(|line| line.strip_prefix("-- nonce: "))
            .expect("nonce");
        let used = if wrong_nonce { "deadbeef" } else { nonce };
        let axiom_json = axioms
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(",");
        let json = format!(
            "{{\"nonce\":\"{used}\",\"name\":\"t\",\"fq_name\":\"t\",\"type_ok\":{},\"axioms\":[{axiom_json}],\"sorry\":{}}}",
            if type_ok { "true" } else { "false" },
            if sorry { "true" } else { "false" }
        );
        fs::write(work_dir.join(verdict_file_name(nonce)), json).expect("verdict");
    }

    fn ok_output(text: &str) -> BatchOutput {
        BatchOutput {
            exit_status: 0,
            stdout: text.to_string(),
            stderr: String::new(),
            timed_out: false,
            out_of_memory: false,
            truncated: false,
        }
    }

    fn proved_outputs() -> Vec<BatchOutput> {
        vec![ok_output("compile ok"), ok_output("harness ok")]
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
        checker_custom(
            dir,
            published,
            outputs,
            FakeSpec {
                axioms: Vec::new(),
                type_ok: true,
                write_verdict: true,
                wrong_nonce: false,
                sorry: false,
            },
        )
    }

    struct FakeSpec {
        axioms: Vec<String>,
        type_ok: bool,
        write_verdict: bool,
        wrong_nonce: bool,
        sorry: bool,
    }

    fn checker_custom(
        dir: PathBuf,
        published: bool,
        outputs: Vec<BatchOutput>,
        spec: FakeSpec,
    ) -> (LeanBatchChecker, CallLog, Flag) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let wrote = Arc::new(Mutex::new(false));
        let runner = FakeRunner {
            outputs,
            calls: Arc::clone(&calls),
            saw_network: Arc::new(Mutex::new(true)),
            wrote_file: Arc::clone(&wrote),
            axioms: spec.axioms,
            type_ok: spec.type_ok,
            write_verdict: spec.write_verdict,
            wrong_nonce: spec.wrong_nonce,
            sorry: spec.sorry,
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
                lean_batch_argv(HARNESS_FILE)
            ]
        );
        assert_eq!(result.exit_status, 0);
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
        assert!(dir.join(CANDIDATE_FILE).is_file());
        let written = fs::read_to_string(dir.join(CANDIDATE_FILE)).expect("read");
        assert!(written.contains("theorem t : True := trivial"));
        assert!(!written.contains("#print axioms"));
        let harness = fs::read_to_string(dir.join(HARNESS_FILE)).expect("harness");
        assert!(harness.contains("collectAxioms"));
        assert!(harness.contains("import Candidate"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sorry_is_not_proved() {
        let dir = work_dir("sorry");
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            proved_outputs(),
            FakeSpec {
                axioms: vec!["sorryAx".to_string()],
                type_ok: true,
                write_verdict: true,
                wrong_nonce: false,
                sorry: true,
            },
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
            truncated: false,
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
                ok_output("compile ok"),
                ok_output("harness ok"),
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
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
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
            truncated: false,
        };
        let (mut checker, _, _) = checker_with(
            dir.clone(),
            true,
            vec![ok_output("compile ok"), ok_output("harness ok"), fail],
        );
        let result = checker.check(&candidate()).expect("check");
        assert!(!result.comparator_paranoid);
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn statement_mismatch_is_not_proved() {
        let dir = work_dir("stmt");
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            proved_outputs(),
            FakeSpec {
                axioms: Vec::new(),
                type_ok: false,
                write_verdict: true,
                wrong_nonce: false,
                sorry: false,
            },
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
            axioms: Vec::new(),
            type_ok: true,
            write_verdict: true,
            wrong_nonce: false,
            sorry: false,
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
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            proved_outputs(),
            FakeSpec {
                axioms: vec!["Lean.trustCompiler".to_string()],
                type_ok: true,
                write_verdict: true,
                wrong_nonce: false,
                sorry: false,
            },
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
            truncated: false,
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
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            proved_outputs(),
            FakeSpec {
                axioms: Vec::new(),
                type_ok: true,
                write_verdict: false,
                wrong_nonce: false,
                sorry: false,
            },
        );
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(!result.axiom_report);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stdout_axiom_lines_are_not_the_verdict() {
        let dir = work_dir("stdout");
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            vec![
                ok_output("'t' does not depend on any axioms"),
                ok_output("'t' does not depend on any axioms"),
            ],
            FakeSpec {
                axioms: Vec::new(),
                type_ok: true,
                write_verdict: false,
                wrong_nonce: false,
                sorry: false,
            },
        );
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_nonce_is_not_proved() {
        let dir = work_dir("nonce");
        let (mut checker, _, _) = checker_custom(
            dir.clone(),
            false,
            proved_outputs(),
            FakeSpec {
                axioms: Vec::new(),
                type_ok: true,
                write_verdict: true,
                wrong_nonce: true,
                sorry: false,
            },
        );
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn eval_fake_report_is_rejected() {
        let dir = work_dir("eval");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let mut cand = candidate();
        cand.source =
            "theorem t : True := trivial\n#eval IO.println \"'t' does not depend on any axioms\""
                .to_string();
        let result = checker.check(&cand).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(calls.lock().expect("lock").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn macro_source_is_rejected() {
        let dir = work_dir("macro");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let mut cand = candidate();
        cand.source = "macro \"x\" : term => `(True)\ntheorem t : True := trivial".to_string();
        let result = checker.check(&cand).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(calls.lock().expect("lock").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn axiom_source_is_rejected() {
        let dir = work_dir("axiom");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let mut cand = candidate();
        cand.source = "axiom h : False\ntheorem t : True := trivial".to_string();
        let result = checker.check(&cand).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
        assert!(calls.lock().expect("lock").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn variable_binder_colon_is_not_the_statement() {
        let source = "variable (h : False)\ntheorem t : True := trivial";
        assert_eq!(checked_statement(source), "True");
        assert_eq!(theorem_name(source).as_deref(), Some("t"));
        let dir = work_dir("var");
        let (mut checker, _, _) = checker_with(dir.clone(), false, proved_outputs());
        let cand = CheckCandidate {
            goal: "True".to_string(),
            source: source.to_string(),
        };
        let result = checker.check(&cand).expect("check");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncated_capture_is_not_proved() {
        let dir = work_dir("trunc");
        let truncated = BatchOutput {
            exit_status: 0,
            stdout: "partial".to_string(),
            stderr: String::new(),
            timed_out: false,
            out_of_memory: false,
            truncated: true,
        };
        let (mut checker, _, _) = checker_with(dir.clone(), false, vec![truncated]);
        let result = checker.check(&candidate()).expect("check");
        assert_ne!(result.verdict, ProofVerdict::Proved);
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
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn comment_does_not_hide_the_theorem_name() {
        let source = "-- theorem other : False\ntheorem t : True := trivial";
        assert_eq!(theorem_name(source).as_deref(), Some("t"));
        assert_eq!(checked_statement(source), "True");
    }

    #[test]
    fn fresh_batch_verdict_calls_check() {
        let dir = work_dir("fresh");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let result = fresh_batch_verdict(&mut checker, &candidate()).expect("check");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
        assert_eq!(calls.lock().expect("lock").len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn passing_candidate_stays_not_proved_with_verifier_disabled() {
        let dir = work_dir("disabled");
        let (mut checker, _, _) = checker_with(dir.clone(), false, proved_outputs());
        let result = checker.check(&candidate()).expect("check");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(result.axiom_report);
        assert!(!result.has_sorry);
        assert!(result.messages.contains(VERIFIER_DISABLED_REASON));
        assert_eq!(
            crate::proof::accept_proved("True", "True", &result, true, false),
            Err(ProofError::NotProved)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_setting_turns_proved_on() {
        let dir = work_dir("noset");
        let (mut checker, _, _) = checker_with(dir.clone(), true, {
            let mut outputs = proved_outputs();
            outputs.push(ok_output("comparator ok"));
            outputs
        });
        checker.set_network_enabled(false);
        std::env::set_var("MELDI_MATH_PROVED", "1");
        std::env::set_var("MELDI_VERIFIER", "on");
        let result = checker.check(&candidate()).expect("check");
        std::env::remove_var("MELDI_MATH_PROVED");
        std::env::remove_var("MELDI_VERIFIER");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert_ne!(result.verdict, ProofVerdict::Proved);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nonce_comes_from_the_os_csprng() {
        let first = fresh_nonce().expect("nonce");
        let second = fresh_nonce().expect("nonce");
        assert_eq!(first.len(), 64);
        assert_eq!(second.len(), 64);
        assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
        assert_ne!(first, second);
        let dir = work_dir("csprng");
        let (mut checker, _, _) = checker_with(dir.clone(), false, proved_outputs());
        let _ = checker.check(&candidate()).expect("check");
        let harness = fs::read_to_string(dir.join(HARNESS_FILE)).expect("harness");
        let nonce = harness
            .lines()
            .find_map(|line| line.strip_prefix("-- nonce: "))
            .expect("nonce");
        assert_eq!(nonce.len(), 64);
        assert!(nonce.chars().all(|ch| ch.is_ascii_hexdigit()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn harness_nonzero_exit_is_not_trusted() {
        let dir = work_dir("hexit");
        let fail = BatchOutput {
            exit_status: 1,
            stdout: String::new(),
            stderr: "harness failed".to_string(),
            timed_out: false,
            out_of_memory: false,
            truncated: false,
        };
        let (mut checker, _, _) =
            checker_with(dir.clone(), false, vec![ok_output("compile ok"), fail]);
        let result = checker.check(&candidate()).expect("check");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert_eq!(result.exit_status, 1);
        assert!(!result.axiom_report);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn utf8_prefilter_keeps_multibyte_chars() {
        let stripped = strip_comments_and_strings("theorem t : True := trivial -- café\nλ");
        assert!(stripped.contains('λ'));
        assert!(!stripped.contains("café"));
        let dir = work_dir("utf8");
        let (mut checker, calls, _) = checker_with(dir.clone(), false, proved_outputs());
        let mut cand = candidate();
        cand.source = "theorem t : True := trivial\n-- λ\n#eval IO.println \"x\"".to_string();
        let result = checker.check(&cand).expect("check");
        assert_eq!(result.verdict, ProofVerdict::NotProved);
        assert!(calls.lock().expect("lock").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_digest_fails_closed() {
        let dir = work_dir("baddigest");
        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = FakeRunner {
            outputs: proved_outputs(),
            calls,
            saw_network: Arc::new(Mutex::new(true)),
            wrote_file: Arc::new(Mutex::new(false)),
            axioms: Vec::new(),
            type_ok: true,
            write_verdict: true,
            wrong_nonce: false,
            sorry: false,
        };
        let mut bad = pins();
        bad.image_digest = "sha256:aa".to_string();
        let mut checker =
            LeanBatchChecker::with_runner(dir.clone(), bad.clone(), bad, false, Box::new(runner));
        assert_eq!(checker.check(&candidate()), Err(ProofError::PinMismatch));
        let _ = fs::remove_dir_all(&dir);
    }
}
