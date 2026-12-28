// SPDX-License-Identifier: Apache-2.0 OR MIT

//! SQLite file store for profile memory.
//! One database file per profile. This crate does not listen.

#![forbid(unsafe_code)]

mod audit_file;
mod host_fs;
mod hosted;
mod local_endpoint;
mod owner_id;
mod private_file;
mod share_file;
mod sqlite;
mod stage_host;

pub use audit_file::FileAudit;
pub use hosted::{
    hosted_kind_ok, hosted_profile_ready, key_name_ok, parse_store_hosted, read_hosted_model,
    save_hosted_model,
};
pub use local_endpoint::{EndpointError, LocalEndpointConfig, DEFAULT_PORTS};

/// Accept one owner directory. It must be a real directory, mode `0700`, owned by this user.
/// A symlink is refused. A missing directory is created at mode `0700`.
pub fn ensure_owner_dir(path: &std::path::Path) -> std::io::Result<()> {
    private_file::ensure_private_dir(path)
}

#[cfg(test)]
mod tests;

use std::path::Path;

use meldi_core::{MemoryError, MemoryStore};

pub use share_file::{load_share_gate, load_share_state, save_share_state};
pub use stage_host::{init_staging, stage_checked_fd, staging_dir, HostStageFs};

pub fn open(root: &Path) -> Result<MemoryStore, MemoryError> {
    let owner_id = owner_id::load_owner_id(root)?;
    Ok(MemoryStore::from_port(
        owner_id,
        Box::new(sqlite::SqliteDurable::new(root, owner_id)),
    ))
}
