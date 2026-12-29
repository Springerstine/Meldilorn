// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Benchmark harness for miniF2F and held-out Mathlib lemmas.
//! ADR-0024 accepts E1 plus E2. This harness reports a real run only.
//! A missing Lean pin, a missing problem file, or a missing binary is NotRun.
//! A score appears only after Lean ran on each local problem file.

use std::fs;
use std::path::Path;
use std::process::Command;

use meldi_core::{
    CheckCandidate, LeanBatchChecker, ProofCheckerPort, ProofVerdict, VERIFIER_DISABLED_REASON,
};

use crate::pins::load_pins;
use crate::runner::ContainerLeanBatchRunner;

/// One harness outcome. Scores stay absent unless a run finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchStatus {
    NotRun,
    Ran,
}

/// Report from one harness call. No score is invented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchReport {
    pub status: BenchStatus,
    pub minif2f_ran: bool,
    pub mathlib_held_out_ran: bool,
    pub minif2f_proved: Option<u32>,
    pub minif2f_total: Option<u32>,
    pub mathlib_held_out_proved: Option<u32>,
    pub mathlib_held_out_total: Option<u32>,
    pub reason: String,
}

/// Run the harness only when Lean, pins, and local problem files exist.
pub fn run_benchmark(root: &Path) -> BenchReport {
    if Command::new("lake").arg("--version").output().is_err() {
        return not_run("lake is not on this host");
    }
    if !root.join("lean-toolchain").is_file() || !root.join("mathlib-commit").is_file() {
        return not_run("no Lean or Mathlib pin was obtained");
    }
    let minif2f = root.join("bench").join("minif2f");
    let held = root.join("bench").join("mathlib-held-out");
    if !minif2f.is_dir() || !held.is_dir() {
        return not_run("miniF2F or held-out Mathlib files are absent");
    }
    let digest = std::env::var("MELDI_MATH_IMAGE_DIGEST").unwrap_or_default();
    if digest.trim().is_empty() {
        return not_run("no image digest was recorded");
    }
    if load_pins(root, &digest).is_err() {
        return not_run("no Lean or Mathlib pin was obtained");
    }
    let minif2f_files = lean_files(&minif2f);
    let held_files = lean_files(&held);
    if minif2f_files.is_empty() || held_files.is_empty() {
        return not_run("miniF2F or held-out Mathlib Lean files are absent");
    }
    let Some((minif2f_proved, minif2f_total)) = score_dir(root, &digest, &minif2f_files) else {
        return not_run("a miniF2F batch check did not finish");
    };
    let Some((held_proved, held_total)) = score_dir(root, &digest, &held_files) else {
        return not_run("a held-out Mathlib batch check did not finish");
    };
    BenchReport {
        status: BenchStatus::Ran,
        minif2f_ran: true,
        mathlib_held_out_ran: true,
        minif2f_proved: Some(minif2f_proved),
        minif2f_total: Some(minif2f_total),
        mathlib_held_out_proved: Some(held_proved),
        mathlib_held_out_total: Some(held_total),
        reason: format!("0 proved: {VERIFIER_DISABLED_REASON}; local files and lake were present"),
    }
}

fn lean_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("lean") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn score_dir(root: &Path, digest: &str, files: &[std::path::PathBuf]) -> Option<(u32, u32)> {
    let pins = load_pins(root, digest).ok()?;
    let mut checker = LeanBatchChecker::with_runner(
        root.to_path_buf(),
        pins.clone(),
        pins,
        false,
        Box::new(ContainerLeanBatchRunner::new()),
    );
    let proved = 0_u32;
    let mut total = 0_u32;
    for path in files {
        let source = read_capped_source(path)?;
        let goal = read_problem_statement(path)?;
        if goal.is_empty() {
            return None;
        }
        let result = checker.check(&CheckCandidate { goal, source }).ok()?;
        total = total.saturating_add(1);
        // Option C: the bench never counts a proved result.
        let _ = (result.verdict == ProofVerdict::Proved, result.axiom_report);
    }
    Some((proved, total))
}

fn read_problem_statement(lean_path: &Path) -> Option<String> {
    let goal_path = lean_path.with_extension("goal");
    let text = read_capped_source(&goal_path)?;
    let goal = text.trim().to_string();
    if goal.is_empty() {
        None
    } else {
        Some(goal)
    }
}

fn read_capped_source(path: &Path) -> Option<String> {
    let bytes = crate::fs_priv::read_capped(path, 65536).ok()?;
    String::from_utf8(bytes).ok()
}

fn not_run(reason: &str) -> BenchReport {
    BenchReport {
        status: BenchStatus::NotRun,
        minif2f_ran: false,
        mathlib_held_out_ran: false,
        minif2f_proved: None,
        minif2f_total: None,
        mathlib_held_out_proved: None,
        mathlib_held_out_total: None,
        reason: format!("{reason}; 0 proved: {VERIFIER_DISABLED_REASON}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_lean_does_not_invent_a_score() {
        let report = run_benchmark(Path::new("/no/such/meldi-math-bench"));
        assert_eq!(report.status, BenchStatus::NotRun);
        assert!(!report.minif2f_ran);
        assert!(!report.mathlib_held_out_ran);
        assert_eq!(report.minif2f_proved, None);
        assert_eq!(report.mathlib_held_out_proved, None);
        assert!(
            report.reason.contains(VERIFIER_DISABLED_REASON),
            "{}",
            report.reason
        );
        assert!(report.reason.contains("0 proved"), "{}", report.reason);
    }
}
