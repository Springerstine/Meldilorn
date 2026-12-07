// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core grant check and granted-path hold.
//! The core checks a read grant before `SandboxPort`.
//! A container plan holds that path read-only.
//! A Wasmtime CLI plan records `PathHold::NotReadOnly`.
//! This crate does not open a socket and does not spawn a runtime.

#![forbid(unsafe_code)]

mod grant;
mod hold;
mod port;

pub use grant::{Approval, Core, CoreDeny, CoreError, FileRule, Manifest};
pub use hold::{plan_granted_path, GrantedPath, HoldError, PathHold, PathHoldPlan, SandboxTier};
pub use port::{SandboxPort, SpyPort};
