// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile memory. The product store is SQLite, one file per profile.
//! A query without a profile id fails. Session notes are not saved.

use std::collections::BTreeMap;
use std::fmt;

use crate::profile::valid_profile_id;

const OWNER_LEN: usize = 16;

pub trait MemoryPort {
    fn set_mode(&mut self, profile_id: &str, mode: MemoryMode) -> Result<(), MemoryError>;
    fn mode(&self, profile_id: &str) -> Result<Option<MemoryMode>, MemoryError>;
    fn insert(&mut self, row: &MemoryRow) -> Result<(), MemoryError>;
    fn rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError>;
    fn delete_rows(&mut self, profile_id: &str) -> Result<(), MemoryError>;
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

    pub fn from_stored(
        profile_id: String,
        owner_id: [u8; OWNER_LEN],
        scope_name: String,
        bytes: Vec<u8>,
    ) -> Self {
        Self {
            profile_id,
            owner_id,
            scope_name,
            bytes,
        }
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
    pub fn from_port(owner_id: [u8; OWNER_LEN], port: Box<dyn MemoryPort>) -> Self {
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

    pub fn mode(&self, profile_id: &str) -> Result<Option<MemoryMode>, MemoryError> {
        require_profile(profile_id)?;
        self.durable.mode(profile_id)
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

    /// Durable rows only. Session notes are not stored.
    pub fn stored_rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError> {
        require_profile(profile_id)?;
        self.durable.rows(profile_id)
    }

    /// Remove durable rows. The memory mode stays. Session notes stay in the process.
    pub fn delete_stored(&mut self, profile_id: &str) -> Result<(), MemoryError> {
        require_profile(profile_id)?;
        self.durable.delete_rows(profile_id)
    }
}

fn require_profile(profile_id: &str) -> Result<(), MemoryError> {
    if valid_profile_id(profile_id) {
        Ok(())
    } else {
        Err(MemoryError::BadId)
    }
}
