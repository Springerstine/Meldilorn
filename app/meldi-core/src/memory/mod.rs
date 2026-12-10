// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile memory. The product store is SQLite, one file per profile.
//! A query without a profile id fails. Session notes are not saved.

mod sqlite;

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::Path;

use crate::profile::valid_profile_id;

use sqlite::SqliteDurable;

const OWNER_LEN: usize = 16;

/// The memory setting for one profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryMode {
    None,
    Session,
    LongTerm,
}

/// One memory row. The owner id is 16 bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct MemoryRow {
    profile_id: String,
    owner_id: [u8; OWNER_LEN],
    scope_name: String,
    bytes: Vec<u8>,
}

impl MemoryRow {
    pub fn profile_id(&self) -> &str {
        &self.profile_id
    }

    pub fn owner_id(&self) -> &[u8; OWNER_LEN] {
        &self.owner_id
    }

    pub fn scope_name(&self) -> &str {
        &self.scope_name
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryError {
    MissingProfileId,
    BadId,
    OwnerMismatch,
    ModeMissing,
    Store,
}

impl fmt::Display for MemoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::MissingProfileId => "a memory query needs a profile id",
            Self::BadId => "the profile id is not one path segment",
            Self::OwnerMismatch => "the owner id does not match",
            Self::ModeMissing => "the profile has no memory mode",
            Self::Store => "the memory store could not use the files",
        };
        formatter.write_str(text)
    }
}

/// Product memory store. The store holds a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_memory_store() {
///     needs_debug::<meldi_core::MemoryStore>();
/// }
/// ```
pub struct MemoryStore {
    owner_id: [u8; OWNER_LEN],
    session: BTreeMap<String, Vec<MemoryRow>>,
    durable: SqliteDurable,
}

impl MemoryStore {
    pub fn open(root: &Path) -> Result<Self, MemoryError> {
        let owner_id = load_or_create_owner(root)?;
        Ok(Self {
            durable: SqliteDurable::new(root, owner_id),
            owner_id,
            session: BTreeMap::new(),
        })
    }

    pub fn owner_id(&self) -> &[u8; OWNER_LEN] {
        &self.owner_id
    }

    pub fn set_mode(&mut self, profile_id: &str, mode: MemoryMode) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        self.durable.set_mode(profile_id, mode)
    }

    pub fn put(&mut self, profile_id: &str, bytes: &[u8]) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        let mode = self
            .durable
            .mode(profile_id)?
            .ok_or(MemoryError::ModeMissing)?;
        let row = MemoryRow {
            profile_id: profile_id.to_string(),
            owner_id: self.owner_id,
            scope_name: "note".to_string(),
            bytes: bytes.to_vec(),
        };
        match mode {
            MemoryMode::None => Ok(()),
            MemoryMode::Session => {
                self.session
                    .entry(profile_id.to_string())
                    .or_default()
                    .push(row);
                Ok(())
            }
            MemoryMode::LongTerm => self.durable.insert(&row),
        }
    }

    pub fn query(&self, profile_id: Option<&str>) -> Result<Vec<MemoryRow>, MemoryError> {
        let Some(profile_id) = profile_id.filter(|id| !id.is_empty()) else {
            return Err(MemoryError::MissingProfileId);
        };
        require_profile(profile_id)?;
        match self.durable.mode(profile_id)? {
            None | Some(MemoryMode::None) => Ok(Vec::new()),
            Some(MemoryMode::Session) => {
                Ok(self.session.get(profile_id).cloned().unwrap_or_default())
            }
            Some(MemoryMode::LongTerm) => self.durable.rows(profile_id),
        }
    }

    pub fn stop(&mut self, profile_id: &str) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        self.session.remove(profile_id);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn stored_row_count(&self, profile_id: &str) -> Result<u64, MemoryError> {
        require_profile(profile_id)?;
        self.durable.stored_row_count(profile_id)
    }

    #[cfg(test)]
    pub(crate) fn durable_contains(
        &self,
        profile_id: &str,
        needle: &[u8],
    ) -> Result<bool, MemoryError> {
        require_profile(profile_id)?;
        self.durable.file_contains(profile_id, needle)
    }
}

#[cfg(test)]
pub(crate) struct FakeMemory {
    owner_id: [u8; OWNER_LEN],
    modes: BTreeMap<String, MemoryMode>,
    rows: BTreeMap<String, Vec<MemoryRow>>,
    session: BTreeMap<String, Vec<MemoryRow>>,
}

#[cfg(test)]
impl FakeMemory {
    pub(crate) fn open() -> Self {
        Self {
            owner_id: [7u8; OWNER_LEN],
            modes: BTreeMap::new(),
            rows: BTreeMap::new(),
            session: BTreeMap::new(),
        }
    }

    pub(crate) fn set_mode(
        &mut self,
        profile_id: &str,
        mode: MemoryMode,
    ) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        self.modes.insert(profile_id.to_string(), mode);
        Ok(())
    }

    pub(crate) fn put(&mut self, profile_id: &str, bytes: &[u8]) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        let mode = self
            .modes
            .get(profile_id)
            .copied()
            .ok_or(MemoryError::ModeMissing)?;
        let row = MemoryRow {
            profile_id: profile_id.to_string(),
            owner_id: self.owner_id,
            scope_name: "note".to_string(),
            bytes: bytes.to_vec(),
        };
        match mode {
            MemoryMode::None => Ok(()),
            MemoryMode::Session => {
                self.session
                    .entry(profile_id.to_string())
                    .or_default()
                    .push(row);
                Ok(())
            }
            MemoryMode::LongTerm => {
                self.rows
                    .entry(profile_id.to_string())
                    .or_default()
                    .push(row);
                Ok(())
            }
        }
    }

    pub(crate) fn query(&self, profile_id: Option<&str>) -> Result<Vec<MemoryRow>, MemoryError> {
        let Some(profile_id) = profile_id.filter(|id| !id.is_empty()) else {
            return Err(MemoryError::MissingProfileId);
        };
        require_profile(profile_id)?;
        match self.modes.get(profile_id).copied() {
            None | Some(MemoryMode::None) => Ok(Vec::new()),
            Some(MemoryMode::Session) => {
                Ok(self.session.get(profile_id).cloned().unwrap_or_default())
            }
            Some(MemoryMode::LongTerm) => self.checked_rows(profile_id),
        }
    }

    pub(crate) fn stop(&mut self, profile_id: &str) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        self.session.remove(profile_id);
        Ok(())
    }

    pub(crate) fn stored_row_count(&self, profile_id: &str) -> Result<u64, MemoryError> {
        require_profile(profile_id)?;
        let count = self.rows.get(profile_id).map(Vec::len).unwrap_or(0);
        u64::try_from(count).map_err(|_| MemoryError::Store)
    }

    fn checked_rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError> {
        let rows = self.rows.get(profile_id).cloned().unwrap_or_default();
        if rows
            .iter()
            .any(|row| row.owner_id != self.owner_id || row.profile_id != profile_id)
        {
            return Err(MemoryError::OwnerMismatch);
        }
        Ok(rows)
    }
}

fn require_profile(profile_id: &str) -> Result<(), MemoryError> {
    if valid_profile_id(profile_id) {
        Ok(())
    } else {
        Err(MemoryError::BadId)
    }
}

fn load_or_create_owner(root: &Path) -> Result<[u8; OWNER_LEN], MemoryError> {
    ensure_dir(root)?;
    let config = root.join("config").join("owner-id");
    let meta = root.join("meta").join("owner-id");
    match (read_owner(&config)?, read_owner(&meta)?) {
        (None, None) => {
            let id = random_owner_id()?;
            write_owner(&config, &id)?;
            write_owner(&meta, &id)?;
            Ok(id)
        }
        (Some(config_id), Some(meta_id)) if config_id == meta_id => Ok(config_id),
        _ => Err(MemoryError::OwnerMismatch),
    }
}

fn random_owner_id() -> Result<[u8; OWNER_LEN], MemoryError> {
    let mut bytes = [0u8; OWNER_LEN];
    let mut file = fs::File::open("/dev/urandom").map_err(|_| MemoryError::Store)?;
    file.read_exact(&mut bytes)
        .map_err(|_| MemoryError::Store)?;
    Ok(bytes)
}

fn read_owner(path: &Path) -> Result<Option<[u8; OWNER_LEN]>, MemoryError> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(MemoryError::Store),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(MemoryError::Store),
        Ok(meta) if meta.len() != 16 => Err(MemoryError::OwnerMismatch),
        Ok(_) => {
            let bytes = fs::read(path).map_err(|_| MemoryError::Store)?;
            let mut id = [0u8; OWNER_LEN];
            if bytes.len() != OWNER_LEN {
                return Err(MemoryError::OwnerMismatch);
            }
            id.copy_from_slice(&bytes);
            Ok(Some(id))
        }
    }
}

fn write_owner(path: &Path, id: &[u8; OWNER_LEN]) -> Result<(), MemoryError> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => fs::remove_file(path).map_err(|_| MemoryError::Store)?,
        Ok(_) => return Err(MemoryError::Store),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(MemoryError::Store),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| MemoryError::Store)?;
    std::io::Write::write_all(&mut file, id).map_err(|_| MemoryError::Store)?;
    file.sync_all().map_err(|_| MemoryError::Store)?;
    Ok(())
}

pub(crate) fn ensure_dir(path: &Path) -> Result<(), MemoryError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(MemoryError::Store),
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(MemoryError::Store),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(path).map_err(|_| MemoryError::Store)
        }
        Err(_) => Err(MemoryError::Store),
    }
}

#[cfg(test)]
mod tests;
