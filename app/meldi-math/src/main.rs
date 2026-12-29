// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Math module process. JSON-RPC 2.0 uses one object per line.
//! Check time has no network. The process does not fetch Lean or Mathlib.

#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;

use meldi_math::{run_benchmark, serve_stdio};

fn main() {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("bench") => {
            let root = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let report = run_benchmark(&root);
            println!(
                "status={:?} minif2f_ran={} mathlib_held_out_ran={} minif2f_proved={:?} minif2f_total={:?} mathlib_held_out_proved={:?} mathlib_held_out_total={:?} reason={}",
                report.status,
                report.minif2f_ran,
                report.mathlib_held_out_ran,
                report.minif2f_proved,
                report.minif2f_total,
                report.mathlib_held_out_proved,
                report.mathlib_held_out_total,
                report.reason
            );
        }
        Some("measure") => {
            println!("spike=not-run reason=no Lean pin was obtained");
        }
        _ => {
            let work = env::var("MELDI_MATH_WORK")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("/scratch"));
            let digest = env::var("MELDI_MATH_IMAGE_DIGEST").unwrap_or_default();
            if serve_stdio(&work, &digest).is_err() {
                std::process::exit(1);
            }
        }
    }
}
