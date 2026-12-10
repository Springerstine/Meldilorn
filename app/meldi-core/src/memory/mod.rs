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

const OWNER_LEN: usize = 16;

pub(crate) trait MemoryPort {
    fn set_mode(&mut self, profile_id: &str, mode: MemoryMode) -> Result<(), MemoryError>;
    fn mode(&self, profile_id: &str) -> Result<Option<MemoryMode>, MemoryError>;
    fn insert(&mut self, row: &MemoryRow) -> Result<(), MemoryError>;
    fn rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError>;
    #[cfg(test)]
    fn stored_row_count(&self, profile_id: &str) -> Result<u64, MemoryError>;
    #[cfg(test)]
    fn file_contains(&self, profile_id: &str, needle: &[u8]) -> Result<bool, MemoryError>;
}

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

    fn wipe(&mut self) {
        self.bytes.fill(0);
        std::hint::black_box(self.bytes.as_slice());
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
    durable: Box<dyn MemoryPort>,
}

impl MemoryStore {
    pub fn open(root: &Path) -> Result<Self, MemoryError> {
        use sqlite::SqliteDurable;
        let owner_id = load_or_create_owner(root)?;
        Ok(Self {
            durable: Box::new(SqliteDurable::new(root, owner_id)),
            owner_id,
            session: BTreeMap::new(),
        })
    }

    #[cfg(test)]
    pub(crate) fn from_port(owner_id: [u8; OWNER_LEN], port: Box<dyn MemoryPort>) -> Self {
        Self {
            owner_id,
            session: BTreeMap::new(),
            durable: port,
        }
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
        if let Some(mut notes) = self.session.remove(profile_id) {
            for note in &mut notes {
                note.wipe();
            }
            std::hint::black_box(&notes);
        }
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
    let parent = path.parent().ok_or(MemoryError::Store)?;
    ensure_dir(parent)?;
    let file_name = path.file_name().ok_or(MemoryError::Store)?;
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(file_name);
    tmp_name.push(".tmp");
    let tmp = parent.join(tmp_name);
    match fs::symlink_metadata(&tmp) {
        Ok(meta) if meta.is_file() => fs::remove_file(&tmp).map_err(|_| MemoryError::Store)?,
        Ok(_) => return Err(MemoryError::Store),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(MemoryError::Store),
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(MemoryError::Store);
        }
    }
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp).map_err(|_| MemoryError::Store)?;
        std::io::Write::write_all(&mut file, id).map_err(|_| MemoryError::Store)?;
        file.sync_all().map_err(|_| MemoryError::Store)?;
    }
    fs::rename(&tmp, path).map_err(|_| MemoryError::Store)?;
    let dir = fs::File::open(parent).map_err(|_| MemoryError::Store)?;
    dir.sync_all().map_err(|_| MemoryError::Store)
}

pub(crate) fn ensure_dir(path: &Path) -> Result<(), MemoryError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(MemoryError::Store),
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(MemoryError::Store),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => create_owner_dir(path),
        Err(_) => Err(MemoryError::Store),
    }
}

fn create_owner_dir(path: &Path) -> Result<(), MemoryError> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).map_err(|_| MemoryError::Store)
}

#[cfg(test)]
mod tests;
