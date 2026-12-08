// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core grant check and granted-path hold.
//! The core stores the read approval. `record_read` is crate-private.
//! `apply_read` takes a grant id.
//! The core canonicalizes the host file and opens that regular file.
//! A non-unix host returns `HostPlatformUnsupported`.
//! Container binding then fails closed. The core emits no mount.
//! A Wasmtime CLI hold is `PathHold::NotReadOnly`. The core returns that error
//! and leaves `SandboxPort` uncalled.
//! This crate does not open a socket and does not spawn a runtime.
//! This crate does not implement crypto.

#![forbid(unsafe_code)]

mod container;
mod grant;
mod hold;
mod host_file;
mod port;

pub use grant::{Approval, Core, CoreDeny, CoreError, FileRule, GrantId, Manifest, OpenedGrant};
pub use hold::{HoldError, PathHold, PathHoldPlan, SandboxTier};

#[cfg(test)]
mod tests;
