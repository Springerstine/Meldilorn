// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Benchmark harness for miniF2F and held-out Mathlib lemmas.
//! ADR-0024 accepts E1 plus E2. This harness reports a real run only.
//! A missing Lean pin, a missing problem file, or a missing binary is NotRun.
//! A score appears only after Lean ran on each local problem file.

use std::fs;
use std::path::Path;
use std::process::Command;

use meldi_core::{lean_batch_argv, LeanBatchRunner};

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
    let minif2f_files = lean_files(&minif2f);
    let held_files = lean_files(&held);
    if minif2f_files.is_empty() || held_files.is_empty() {
        return not_run("miniF2F or held-out Mathlib Lean files are absent");
    }
    let Some((minif2f_proved, minif2f_total)) = score_dir(root, &minif2f_files) else {
        return not_run("a miniF2F batch check did not finish");
    };
    let Some((held_proved, held_total)) = score_dir(root, &held_files) else {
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
        reason: "local files and lake were present; each file ran lake env lean".to_string(),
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

fn score_dir(root: &Path, files: &[std::path::PathBuf]) -> Option<(u32, u32)> {
    let mut runner = ContainerLeanBatchRunner::new();
    let mut proved = 0_u32;
    let mut total = 0_u32;
    for path in files {
        let name = path.file_name()?.to_str()?;
        let argv = lean_batch_argv(name);
        let work = path.parent().unwrap_or(root);
        let out = runner.run_batch(&argv, work, false).ok()?;
        total = total.saturating_add(1);
        if out.exit_status == 0 && !out.timed_out {
            proved = proved.saturating_add(1);
        }
    }
    Some((proved, total))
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
        reason: reason.to_string(),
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
    }
}
