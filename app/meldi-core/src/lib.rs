// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core grant check and granted-path hold.
//! The core stores the read approval. `record_read` is crate-private.
//! `apply_read` takes a grant id.
//! The core canonicalizes the host file and opens that regular file.
//! A non-unix host returns `HostPlatformUnsupported`.
//! Container binding then fails closed. The core emits no mount.
//! A Wasmtime CLI hold is `PathHold::NotReadOnly`. The core returns that error
//! and leaves `SandboxPort` uncalled.
//! The profile store saves, diffs, rolls back, and copies a profile.
//! Profile files are strict JSON. The codec sits behind a port.
//! Memory is per profile. The product store is one SQLite file per profile.
//! A private staging copy reads a checked fd. It emits no mount.
//! The local model client calls loopback only. It does not listen.
//! `new` does not open a socket. This crate does not spawn a runtime.
//! TLS uses rustls. The key exchange is X25519MLKEM768 only. This crate does not sign.

#![forbid(unsafe_code)]

mod container;
mod grant;
mod hold;
mod host_file;
mod memory;
mod model_client;
mod owner_fs;
mod port;
mod profile;
mod safety;
mod stage;
mod stage_fs;

pub use grant::{Approval, Core, CoreDeny, CoreError, FileRule, GrantId, Manifest, OpenedGrant};
pub use hold::{HoldError, PathHold, PathHoldPlan, SandboxTier};
pub use memory::{MemoryError, MemoryMode, MemoryRow, MemoryStore};
pub use model_client::{ClientError, LocalAnswer, LocalClient, LocalKind, LocalTarget};
pub use profile::{
    save_conflict_labels, PlainDiff, Profile, ProfileStore, SaveChoice, StoreError, Version,
};
pub use safety::{
    AuditError, AuditPort, AuditRow, Decision, Outcome, PolicyPort, Rule, SafetyError,
    SafetyProfile, SecretName,
};
pub use stage::{
    init_staging, owner_data_dir, stage_checked_fd, staging_dir, startup_sweep, StageError,
    StagedCopy,
};

#[cfg(test)]
mod tests;
