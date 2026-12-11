// SPDX-License-Identifier: Apache-2.0 OR MIT

//! SQLite file store for profile memory.
//! One database file per profile. This crate does not listen.

#![forbid(unsafe_code)]

mod sqlite;

#[cfg(test)]
mod tests;

use std::path::Path;

use meldi_core::{MemoryError, MemoryStore};

pub fn open(root: &Path) -> Result<MemoryStore, MemoryError> {
    let owner_id = meldi_core::load_owner_id(root)?;
    Ok(MemoryStore::from_port(
        owner_id,
        Box::new(sqlite::SqliteDurable::new(root, owner_id)),
    ))
}
