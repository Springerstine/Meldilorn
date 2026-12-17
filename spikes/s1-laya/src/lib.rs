// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Spike S1 runner. It reads a local Laya directory. It does not open the network.

mod candle_run;
mod ort_run;
mod plan;
mod questions;
mod revision;
mod sequence;

pub use candle_run::run_candle;
pub use ort_run::{onnx_present, ort_saw_file, ort_status};
pub use plan::{after_candle, AfterCandle};
pub use questions::{load_question_file, score_question_file, ScoredAnswer};
pub use revision::{check_revision_text, check_weight_file, PIN_FULL, PIN_PREFIX, WEIGHT_SHA256};
pub use sequence::{build_sequence, temp_bucket, QKind, Question, Tok};

use std::path::Path;

#[derive(Debug)]
pub struct RunReport {
    pub revision_ok: bool,
    pub revision_error: Option<String>,
    pub candle_error: Option<String>,
    pub candle: Option<candle_run::CandleAnswer>,
    pub ort: ort_run::OrtStatus,
    pub after: AfterCandle,
}

/// Run the spike on a local directory. This function does not download files.
pub fn run_local(dir: &Path) -> RunReport {
    let revision = match std::fs::read_to_string(dir.join("revision.txt")) {
        Ok(text) => check_revision_text(&text).map(|_| ()),
        Err(err) => Err(format!("local revision.txt: {err}")),
    };
    if let Err(err) = revision {
        let ort = ort_status(dir);
        let after = after_candle(false, ort_saw_file(&ort));
        return RunReport {
            revision_ok: false,
            revision_error: Some(err),
            candle_error: None,
            candle: None,
            ort,
            after,
        };
    }
    // Check the weight hash before any model load. A mismatch stops the run.
    if let Err(err) = check_weight_file(&dir.join("model.safetensors")) {
        let ort = ort_status(dir);
        let after = after_candle(false, ort_saw_file(&ort));
        return RunReport {
            revision_ok: true,
            revision_error: None,
            candle_error: Some(err),
            candle: None,
            ort,
            after,
        };
    }
    let candle = run_candle(dir);
    let ort = ort_status(dir);
    let candle_ok = candle.is_ok();
    let after = after_candle(candle_ok, ort_saw_file(&ort));
    RunReport {
        revision_ok: true,
        revision_error: None,
        candle_error: candle.as_ref().err().cloned(),
        candle: candle.ok(),
        ort,
        after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("spike-s1-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pin_prefix_is_ad9acb97() {
        assert_eq!(PIN_PREFIX, "ad9acb97");
        assert!(PIN_FULL.starts_with(PIN_PREFIX));
    }

    #[test]
    fn rejects_other_revision() {
        let err = check_revision_text("deadbeef\n").unwrap_err();
        assert!(err.contains(PIN_FULL));
    }

    #[test]
    fn rejects_prefix_only_revision() {
        let err = check_revision_text("ad9acb97\n").unwrap_err();
        assert!(err.contains(PIN_FULL));
        let err = check_revision_text("ad9acb97ffffffffffffffffffffffffffffffff\n").unwrap_err();
        assert!(err.contains(PIN_FULL));
        assert!(check_revision_text(&format!("{PIN_FULL}\n")).is_ok());
    }

    #[test]
    fn sha256_of_abc_matches_known_digest() {
        let dir = scratch("sha");
        let path = dir.join("tiny.bin");
        fs::write(&path, b"abc").unwrap();
        let got = revision::sha256_file(&path).unwrap();
        assert_eq!(
            got,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_weight_hash_does_not_load() {
        let dir = scratch("bad-weight");
        fs::write(dir.join("revision.txt"), format!("{PIN_FULL}\n")).unwrap();
        fs::write(dir.join("model.safetensors"), b"not-the-checkpoint").unwrap();
        let report = run_local(&dir);
        assert!(report.revision_ok);
        assert!(report.candle.is_none());
        let err = report.candle_error.unwrap();
        assert!(err.contains("sha256"));
        assert!(err.contains(WEIGHT_SHA256));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_revision_is_local_error() {
        let dir = scratch("missing-rev");
        let report = run_local(&dir);
        assert!(!report.revision_ok);
        let err = report.revision_error.unwrap();
        assert!(err.contains("revision.txt"));
        assert!(!err.contains("http://"));
        assert!(!err.contains("https://"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn source_has_no_hub_client() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("pyo3"));
        assert!(!cargo.contains("reqwest"));
        let hub = format!("https://{}.co", "huggingface");
        for src in [
            include_str!("lib.rs"),
            include_str!("candle_run.rs"),
            include_str!("questions.rs"),
            include_str!("main.rs"),
        ] {
            assert!(!src.contains(&hub), "runner source must not name a hub URL");
        }
    }

    #[test]
    fn missing_onnx_does_not_invoke_python() {
        let dir = scratch("no-onnx");
        fs::write(dir.join("revision.txt"), format!("{PIN_FULL}\n")).unwrap();
        let status = ort_status(&dir);
        let text = status.to_string();
        assert!(text.contains("model.onnx"));
        assert!(!text.to_lowercase().contains("python"));
        assert!(!onnx_present(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ort_only_after_candle_failure_and_file() {
        assert_eq!(after_candle(true, false), AfterCandle::Done);
        assert_eq!(after_candle(true, true), AfterCandle::Done);
        assert_eq!(after_candle(false, true), AfterCandle::TryOrt);
        assert_eq!(after_candle(false, false), AfterCandle::StopNoOrtFile);
    }
}
