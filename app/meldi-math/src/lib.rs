// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! In-container math research module. ADR-0024 accepts A2, C1, B1, and D2.
//! The module writes one Lean file and runs `lake env lean`. There is no REPL.
//! The final verdict is a fresh batch run. Check time has no network.
//! `meldi-core` does not spawn this process. The container starts this crate.

mod bench;
mod fs_priv;
mod pins;
mod runner;
mod serve;
mod store;

pub use bench::{run_benchmark, BenchReport, BenchStatus};
pub use pins::{load_pins, PinError, LEAN_TOOLCHAIN_UNOBTAINED, MATHLIB_COMMIT_UNOBTAINED};
pub use runner::ContainerLeanBatchRunner;
pub use serve::{serve_stdio, MATH_MODULE_NAME};
pub use store::SqliteProofStore;

/// Documented host-kill ceiling. The measurement spike did not run.
/// This crate does not invent a larger cap.
pub const KILL_SECS_CEILING: u64 = 30;
