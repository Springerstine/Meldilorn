// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core grant check and granted-path hold.
//! The core checks a read grant before `SandboxPort`.
//! A container plan mounts that file read-only.
//! A Wasmtime CLI hold is `PathHold::NotReadOnly`. The core returns that error
//! and leaves `SandboxPort` uncalled.
//! This crate does not open a socket and does not spawn a runtime.

#![forbid(unsafe_code)]

mod grant;
mod hold;
mod port;

pub use grant::{Approval, Core, CoreDeny, CoreError, FileRule, Manifest, ReadGrant};
pub use hold::{HoldError, PathHold, PathHoldPlan, SandboxTier};

#[cfg(test)]
mod tests;
