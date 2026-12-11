// SPDX-License-Identifier: Apache-2.0 OR MIT

//! SQLite file store for profile memory.
//! One database file per profile. This crate does not listen.

#![forbid(unsafe_code)]

mod host_fs;
mod owner_id;
mod share_file;
mod sqlite;
mod stage_host;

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
