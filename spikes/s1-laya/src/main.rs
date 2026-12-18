// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Local Laya spike runner. Pass a directory that already holds the pinned files.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use spike_s1_laya::{
    run_local, score_question_file, AfterCandle, PIN_FULL, PIN_PREFIX, WEIGHT_SHA256,
};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let mut model_dir: Option<PathBuf> = None;
    let mut questions: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model-dir" => model_dir = args.next().map(PathBuf::from),
            "--questions" => {
                let Some(path) = args.next() else {
                    eprintln!("pass --questions FILE");
                    return ExitCode::from(1);
                };
                questions = Some(PathBuf::from(path));
            }
            "--help" | "-h" => {
                eprintln!("Usage: spike-s1-laya --model-dir DIR [--questions FILE]");
                eprintln!("The directory must already contain the pinned local files.");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument {other}");
                return ExitCode::from(1);
            }
        }
    }
    let Some(dir) = model_dir else {
        eprintln!("pass --model-dir DIR");
        return ExitCode::from(1);
    };
    if let Some(path) = questions {
        if !dir.is_dir() {
            eprintln!("local directory does not exist: {}", dir.display());
            return ExitCode::from(1);
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                eprintln!("question file: {err}");
                return ExitCode::from(1);
            }
        };
        let scored = match score_question_file(&dir, &text) {
            Ok(scored) => scored,
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
        };
        let body = serde_json::json!({
            "role": "rust-candle",
            "revision": PIN_FULL,
            "weight_sha256": WEIGHT_SHA256,
            "answers": scored,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&body).unwrap_or_else(|err| err.to_string())
        );
        return ExitCode::SUCCESS;
    }
    if !dir.is_dir() {
        eprintln!("local directory does not exist: {}", dir.display());
        return ExitCode::from(1);
    }
    let report = run_local(&dir);
    let body = serde_json::json!({
        "pin_prefix": PIN_PREFIX,
        "revision_ok": report.revision_ok,
        "revision_error": report.revision_error,
        "candle_ok": report.candle.is_some(),
        "candle_error": report.candle_error,
        "candle": report.candle,
        "ort": report.ort.to_string(),
        "after_candle": format!("{:?}", report.after),
        "python_in_core": false,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&body).unwrap_or_else(|err| err.to_string())
    );
    if report.candle.is_some() && matches!(report.after, AfterCandle::Done) {
        ExitCode::SUCCESS
    } else if report.revision_ok {
        ExitCode::from(2)
    } else {
        ExitCode::from(1)
    }
}
