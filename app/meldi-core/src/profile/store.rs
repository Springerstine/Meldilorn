// SPDX-License-Identifier: Apache-2.0 OR MIT

//! File store for profile versions.
//! The store calls the codec port. It does not parse JSON text.

use std::fmt;
use std::fs::{self, OpenOptions};
#[cfg(unix)]
use std::io::Read;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::bundle::{decode_lock_pins, encode_lock_pins, ModulePin};
use super::codec::ProfileCodec;
use super::{saved_profile_id_ok, valid_profile_id, Profile, SaveChoice, StoreError};

/// The store holds a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_profile_store() {
///     needs_debug::<meldi_core::ProfileStore>();
/// }
/// ```
pub struct ProfileStore {
    root: PathBuf,
    codec: Box<dyn ProfileCodec>,
}

impl ProfileStore {
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        use super::codec::StrictJson;
        ensure_dir(root)?;
        Ok(Self {
            root: root.to_path_buf(),
            codec: Box::new(StrictJson),
        })
    }

    pub fn save(
        &mut self,
        profile: &Profile,
        note: Option<&str>,
        choice: Option<SaveChoice<'_>>,
    ) -> Result<Version, StoreError> {
        let pins = match self.pins(profile.id()) {
            Ok(pins) => pins,
            Err(StoreError::UnknownProfile) => Vec::new(),
            Err(StoreError::Codec) if matches!(choice, Some(SaveChoice::KeepMine)) => Vec::new(),
            Err(err) => return Err(err),
        };
        self.save_with_pins(profile, &pins, note, choice)
    }

    pub fn pins(&self, id: &str) -> Result<Vec<ModulePin>, StoreError> {
        let latest = self.latest_id(id)?;
        let (_, lock_bytes) = self.version_files(id, latest)?;
        decode_lock_pins(&lock_bytes).map_err(|_| StoreError::Codec)
    }

    pub fn save_with_pins(
        &mut self,
        profile: &Profile,
        pins: &[ModulePin],
        note: Option<&str>,
        choice: Option<SaveChoice<'_>>,
    ) -> Result<Version, StoreError> {
        if !saved_profile_id_ok(profile.id()) {
            return Err(StoreError::BadId);
        }
        if pins_have_duplicate_ids(pins) {
            return Err(StoreError::Codec);
        }
        if profile.hosted_model().is_some() && profile.offline_only() {
            return Err(StoreError::BadModel);
        }
        if self.outside_edit(profile.id())? {
            return self.resolve_outside_edit(profile, pins, note, choice);
        }
        if let Some(choice) = choice {
            let recover = matches!(choice, SaveChoice::KeepMine)
                && self.latest_lock_is_foreign(profile.id())?;
            if !recover {
                return Err(StoreError::ChoiceNeedsEdit);
            }
        }
        let bytes = self
            .codec
            .encode_profile(profile)
            .map_err(|_| StoreError::Codec)?;
        let lock = if pins.is_empty() {
            self.codec.encode_lock()
        } else {
            encode_lock_pins(pins)
        };
        self.commit_bytes(profile.id(), &bytes, &lock, note)
    }

    pub fn diff(&self, id: &str, from: u64, to: u64) -> Result<PlainDiff, StoreError> {
        let left = self.profile_at(id, from)?;
        let right = self.profile_at(id, to)?;
        Ok(PlainDiff {
            tools: tool_names_that_differ(left.tools(), right.tools()),
        })
    }

    pub fn rollback(
        &mut self,
        id: &str,
        version: u64,
        note: Option<&str>,
    ) -> Result<Version, StoreError> {
        self.require_id(id)?;
        if self.outside_edit(id)? {
            return Err(StoreError::OutsideEdit);
        }
        self.require_version(id, version)?;
        let latest = self.latest_id(id)?;
        let current = self.profile_at(id, latest)?;
        let (profile_bytes, lock_bytes) = self.version_files(id, version)?;
        if current.offline_only() {
            let old = self
                .codec
                .decode_profile(&profile_bytes)
                .map_err(|_| StoreError::Codec)?;
            if !old.offline_only() {
                let kept = old.with_offline_only(true);
                let bytes = self
                    .codec
                    .encode_profile(&kept)
                    .map_err(|_| StoreError::Codec)?;
                return self.commit_bytes(id, &bytes, &lock_bytes, note);
            }
            if old.hosted_model().is_some() {
                let kept = old
                    .with_hosted_model(None)
                    .map_err(|_| StoreError::BadModel)?
                    .with_offline_only(true);
                let bytes = self
                    .codec
                    .encode_profile(&kept)
                    .map_err(|_| StoreError::Codec)?;
                return self.commit_bytes(id, &bytes, &lock_bytes, note);
            }
        }
        self.commit_bytes(id, &profile_bytes, &lock_bytes, note)
    }

    pub fn copy(&mut self, from: &str, to: &str) -> Result<Version, StoreError> {
        if from == to {
            return Err(StoreError::SameId);
        }
        let latest = self.latest_id(from)?;
        let profile = self.profile_at(from, latest)?;
        let pins = self.pins(from)?;
        self.write_new_profile(&profile, to, &pins, None)
    }

    pub fn list(&self) -> Result<Vec<crate::ui::ProfileSummary>, StoreError> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(|_| StoreError::Io)? {
            let entry = entry.map_err(|_| StoreError::Io)?;
            let Some(id) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !valid_profile_id(&id) {
                continue;
            }
            let dir = self.root.join(&id);
            match fs::symlink_metadata(&dir).map_err(|_| StoreError::Io)? {
                meta if meta.file_type().is_symlink() => return Err(StoreError::Io),
                meta if meta.is_dir() => {}
                _ => continue,
            }
            match self.latest_id(&id) {
                Ok(_) => ids.push(id),
                Err(StoreError::UnknownProfile) => continue,
                Err(err) => return Err(err),
            }
        }
        ids.sort();
        let mut rows = Vec::with_capacity(ids.len());
        for id in ids {
            let version = self.latest_id(&id)?;
            let profile = self.profile_at(&id, version)?;
            rows.push(crate::ui::ProfileSummary {
                id: profile.id().to_string(),
                name: profile.name().to_string(),
                model: profile.model().cloned(),
                version,
                offline_only: profile.offline_only(),
                needs_network: crate::offline::modules_that_need_network(&profile),
            });
        }
        Ok(rows)
    }

    pub fn latest(&self, id: &str) -> Result<Version, StoreError> {
        let version = self.latest_id(id)?;
        self.read_version(id, version)
    }

    pub fn history(&self, id: &str) -> Result<Vec<Version>, StoreError> {
        self.require_id(id)?;
        let ids = version_ids(&self.profile_dir(id)?)?;
        if ids.is_empty() {
            return Err(StoreError::UnknownProfile);
        }
        let mut versions = Vec::with_capacity(ids.len());
        for version in ids {
            versions.push(self.read_version(id, version)?);
        }
        Ok(versions)
    }

    pub fn profile_at(&self, id: &str, version: u64) -> Result<Profile, StoreError> {
        self.require_version(id, version)?;
        let (bytes, _) = self.version_files(id, version)?;
        self.codec
            .decode_profile(&bytes)
            .map_err(|_| StoreError::Codec)
    }

    fn resolve_outside_edit(
        &mut self,
        profile: &Profile,
        pins: &[ModulePin],
        note: Option<&str>,
        choice: Option<SaveChoice<'_>>,
    ) -> Result<Version, StoreError> {
        match choice {
            None => Err(StoreError::OutsideEdit),
            Some(SaveChoice::KeepMine) => {
                if !saved_profile_id_ok(profile.id()) {
                    return Err(StoreError::BadId);
                }
                let bytes = self
                    .codec
                    .encode_profile(profile)
                    .map_err(|_| StoreError::Codec)?;
                let lock = if pins.is_empty() {
                    self.codec.encode_lock()
                } else {
                    encode_lock_pins(pins)
                };
                self.commit_bytes(profile.id(), &bytes, &lock, note)
            }
            Some(SaveChoice::KeepTheirs) => {
                let (profile_bytes, lock_bytes) = self.head_bytes(profile.id())?;
                let decoded = self
                    .codec
                    .decode_profile(&profile_bytes)
                    .map_err(|_| StoreError::Codec)?;
                if decoded.id() != profile.id() {
                    return Err(StoreError::Codec);
                }
                self.codec
                    .accept_strict(&lock_bytes)
                    .map_err(|_| StoreError::Codec)?;
                decode_lock_pins(&lock_bytes).map_err(|_| StoreError::Codec)?;
                self.commit_bytes(profile.id(), &profile_bytes, &lock_bytes, note)
            }
            Some(SaveChoice::SaveAsCopy { new_id }) => {
                self.write_new_profile(profile, new_id, pins, note)
            }
        }
    }

    fn write_new_profile(
        &mut self,
        profile: &Profile,
        id: &str,
        pins: &[ModulePin],
        note: Option<&str>,
    ) -> Result<Version, StoreError> {
        if !saved_profile_id_ok(id) || id == profile.id() {
            return Err(if id == profile.id() {
                StoreError::SameId
            } else {
                StoreError::BadId
            });
        }
        let dir = self.profile_dir(id)?;
        if dir.exists() {
            return Err(StoreError::ProfileExists);
        }
        let stored = Profile::from_parts(
            id,
            profile.owner_id(),
            profile.name(),
            profile.tools().to_vec(),
            profile.model().cloned(),
            profile.offline_only(),
        )
        .map_err(|_| StoreError::BadId)?
        .with_saved_controls(profile);
        let bytes = self
            .codec
            .encode_profile(&stored)
            .map_err(|_| StoreError::Codec)?;
        let lock = if pins.is_empty() {
            self.codec.encode_lock()
        } else {
            encode_lock_pins(pins)
        };
        self.commit_bytes(id, &bytes, &lock, note)
    }

    fn commit_bytes(
        &mut self,
        id: &str,
        profile_bytes: &[u8],
        lock_bytes: &[u8],
        note: Option<&str>,
    ) -> Result<Version, StoreError> {
        let dir = self.profile_dir(id)?;
        require_real_dir(&dir)?;
        let versions = dir.join("versions");
        require_real_dir(&versions)?;
        let next = next_version_id(&version_ids(&dir)?)?;
        let version_dir = versions.join(next.to_string());
        let timestamp = unix_time()?;
        let meta = self.codec.encode_version(timestamp, note);
        write_version_dir(&version_dir, profile_bytes, lock_bytes, &meta)?;
        crate::owner_fs::fsync_dir(&version_dir).map_err(|_| StoreError::Io)?;
        crate::owner_fs::fsync_dir(&versions).map_err(|_| StoreError::Io)?;
        write_atomic(&dir, "profile.json", profile_bytes)?;
        write_atomic(&dir, "profile.lock.json", lock_bytes)?;
        crate::owner_fs::fsync_dir(&dir).map_err(|_| StoreError::Io)?;
        self.read_version(id, next)
    }

    fn outside_edit(&self, id: &str) -> Result<bool, StoreError> {
        let dir = self.profile_dir(id)?;
        match real_dir(&dir)? {
            RealDir::Missing => return Ok(false),
            RealDir::Present => {}
        }
        let ids = version_ids(&dir)?;
        match (ids.last().copied(), head_state(&dir)?) {
            (_, Head::Partial) => Ok(true),
            (None, Head::Absent) => Ok(false),
            (None, Head::Present(_, _)) => Ok(true),
            (Some(_), Head::Absent) => Ok(true),
            (Some(latest), Head::Present(profile_bytes, lock_bytes)) => {
                let (saved_profile, saved_lock) = self.version_files(id, latest)?;
                Ok(saved_profile != profile_bytes || saved_lock != lock_bytes)
            }
        }
    }

    fn head_bytes(&self, id: &str) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
        match head_state(&self.profile_dir(id)?)? {
            Head::Present(profile_bytes, lock_bytes) => Ok((profile_bytes, lock_bytes)),
            Head::Absent | Head::Partial => Err(StoreError::Io),
        }
    }

    fn latest_id(&self, id: &str) -> Result<u64, StoreError> {
        self.require_id(id)?;
        version_ids(&self.profile_dir(id)?)?
            .last()
            .copied()
            .ok_or(StoreError::UnknownProfile)
    }

    fn latest_lock_is_foreign(&self, id: &str) -> Result<bool, StoreError> {
        match self.pins(id) {
            Ok(_) => Ok(false),
            Err(StoreError::Codec) => Ok(true),
            Err(StoreError::UnknownProfile) => Ok(false),
            Err(err) => Err(err),
        }
    }

    fn require_id(&self, id: &str) -> Result<(), StoreError> {
        if valid_profile_id(id) {
            Ok(())
        } else {
            Err(StoreError::BadId)
        }
    }

    fn require_version(&self, id: &str, version: u64) -> Result<(), StoreError> {
        self.require_id(id)?;
        let dir = self.profile_dir(id)?;
        if !dir.exists() {
            return Err(StoreError::UnknownProfile);
        }
        let ids = version_ids(&dir)?;
        if ids.is_empty() {
            return Err(StoreError::UnknownProfile);
        }
        if ids.contains(&version) {
            Ok(())
        } else {
            Err(StoreError::UnknownVersion)
        }
    }

    fn profile_dir(&self, id: &str) -> Result<PathBuf, StoreError> {
        self.require_id(id)?;
        let dir = self.root.join(id);
        match real_dir(&dir)? {
            RealDir::Missing | RealDir::Present => Ok(dir),
        }
    }

    fn version_files(&self, id: &str, version: u64) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
        let dir = self.version_dir(id, version)?;
        Ok((
            read_regular(&dir.join("profile.json"))?,
            read_regular(&dir.join("profile.lock.json"))?,
        ))
    }

    fn read_version(&self, id: &str, version: u64) -> Result<Version, StoreError> {
        let dir = self.version_dir(id, version)?;
        let (profile_bytes, lock_bytes) = self.version_files(id, version)?;
        let meta = read_regular(&dir.join("version.json"))?;
        let (timestamp, note) = self
            .codec
            .decode_version(&meta)
            .map_err(|_| StoreError::Codec)?;
        Ok(Version {
            id: version,
            timestamp,
            note,
            profile_bytes,
            lock_bytes,
        })
    }

    fn version_dir(&self, id: &str, version: u64) -> Result<PathBuf, StoreError> {
        Ok(self
            .profile_dir(id)?
            .join("versions")
            .join(version.to_string()))
    }
}

/// One saved version. The note is absent until a save sets it.
#[derive(Clone, PartialEq, Eq)]
pub struct Version {
    id: u64,
    timestamp: u64,
    note: Option<String>,
    profile_bytes: Vec<u8>,
    lock_bytes: Vec<u8>,
}

impl Version {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn timestamp(&self) -> u64 {
        self.timestamp
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn profile_bytes(&self) -> &[u8] {
        &self.profile_bytes
    }

    pub fn lock_bytes(&self) -> &[u8] {
        &self.lock_bytes
    }
}

/// Names of tools that differ. The list is the plain diff.
#[derive(Clone, PartialEq, Eq)]
pub struct PlainDiff {
    tools: Vec<String>,
}

impl PlainDiff {
    pub fn tool_names(&self) -> &[String] {
        &self.tools
    }
}

impl fmt::Display for PlainDiff {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for name in &self.tools {
            if !first {
                formatter.write_str("\n")?;
            }
            first = false;
            formatter.write_str(name)?;
        }
        Ok(())
    }
}

fn tool_names_that_differ(left: &[String], right: &[String]) -> Vec<String> {
    let mut used = vec![false; right.len()];
    let mut names = Vec::new();
    for tool in left {
        if let Some(index) = right
            .iter()
            .enumerate()
            .find(|(index, other)| !used[*index] && *other == tool)
            .map(|(index, _)| index)
        {
            used[index] = true;
        } else {
            names.push(tool.clone());
        }
    }
    for (index, tool) in right.iter().enumerate() {
        if !used[index] {
            names.push(tool.clone());
        }
    }
    names
}

enum Head {
    Absent,
    Partial,
    Present(Vec<u8>, Vec<u8>),
}

fn head_state(dir: &Path) -> Result<Head, StoreError> {
    let profile = dir.join("profile.json");
    let lock = dir.join("profile.lock.json");
    match (regular_exists(&profile)?, regular_exists(&lock)?) {
        (false, false) => Ok(Head::Absent),
        (true, true) => Ok(Head::Present(read_regular(&profile)?, read_regular(&lock)?)),
        _ => Ok(Head::Partial),
    }
}

fn regular_exists(path: &Path) -> Result<bool, StoreError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(StoreError::Io),
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(StoreError::Io),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(StoreError::Io),
    }
}

fn version_ids(profile_dir: &Path) -> Result<Vec<u64>, StoreError> {
    let versions = profile_dir.join("versions");
    match real_dir(&versions)? {
        RealDir::Missing => return Ok(Vec::new()),
        RealDir::Present => {}
    }
    let mut ids = Vec::new();
    for entry in fs::read_dir(&versions).map_err(|_| StoreError::Io)? {
        let entry = entry.map_err(|_| StoreError::Io)?;
        let meta = fs::symlink_metadata(entry.path()).map_err(|_| StoreError::Io)?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(StoreError::Io);
        }
        let name = entry.file_name();
        let Some(text) = name.to_str() else {
            return Err(StoreError::Io);
        };
        let Some(id) = canonical_version_id(text) else {
            return Err(StoreError::Io);
        };
        ids.push(id);
    }
    ids.sort_unstable();
    for (index, id) in ids.iter().enumerate() {
        let expected = u64::try_from(index)
            .map_err(|_| StoreError::Io)?
            .checked_add(1)
            .ok_or(StoreError::Io)?;
        if *id != expected {
            return Err(StoreError::Io);
        }
    }
    Ok(ids)
}

fn canonical_version_id(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    let id = text.parse().ok()?;
    if id == 0 {
        None
    } else {
        Some(id)
    }
}

fn next_version_id(ids: &[u64]) -> Result<u64, StoreError> {
    match ids.last() {
        None => Ok(1),
        Some(last) => last.checked_add(1).ok_or(StoreError::IdsExhausted),
    }
}

fn unix_time() -> Result<u64, StoreError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| StoreError::Io)
}

fn ensure_dir(path: &Path) -> Result<(), StoreError> {
    match real_dir(path)? {
        RealDir::Present => crate::owner_fs::tighten_dir(path).map_err(|_| StoreError::Io),
        RealDir::Missing => create_owner_dir(path),
    }
}

enum RealDir {
    Missing,
    Present,
}

fn real_dir(path: &Path) -> Result<RealDir, StoreError> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(RealDir::Missing),
        Err(_) => Err(StoreError::Io),
        Ok(meta) if meta.file_type().is_symlink() => Err(StoreError::Io),
        Ok(meta) if meta.is_dir() => Ok(RealDir::Present),
        Ok(_) => Err(StoreError::Io),
    }
}

fn require_real_dir(path: &Path) -> Result<(), StoreError> {
    match real_dir(path)? {
        RealDir::Missing => create_owner_dir(path),
        RealDir::Present => crate::owner_fs::tighten_dir(path).map_err(|_| StoreError::Io),
    }
}

fn create_owner_dir(path: &Path) -> Result<(), StoreError> {
    crate::owner_fs::ensure_owner_dir(path).map_err(|_| StoreError::Io)
}

fn read_regular(path: &Path) -> Result<Vec<u8>, StoreError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = OpenOptions::new();
        options.read(true).create(false);
        options.custom_flags(crate::host_file::O_NOFOLLOW | crate::host_file::O_NONBLOCK);
        let mut file = options.open(path).map_err(|_| StoreError::Io)?;
        let meta = file.metadata().map_err(|_| StoreError::Io)?;
        if !meta.is_file() || !crate::owner_fs::single_link(&meta) {
            return Err(StoreError::Io);
        }
        crate::owner_fs::tighten_file(path).map_err(|_| StoreError::Io)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|_| StoreError::Io)?;
        Ok(bytes)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(StoreError::Io)
    }
}

fn write_version_dir(
    dir: &Path,
    profile_bytes: &[u8],
    lock_bytes: &[u8],
    meta: &[u8],
) -> Result<(), StoreError> {
    match real_dir(dir)? {
        RealDir::Present => return Err(StoreError::Io),
        RealDir::Missing => ensure_dir(dir)?,
    }
    let wrote = write_atomic(dir, "profile.json", profile_bytes)
        .and_then(|_| write_atomic(dir, "profile.lock.json", lock_bytes))
        .and_then(|_| write_atomic(dir, "version.json", meta));
    if wrote.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    wrote
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let tmp = dir.join(format!(".{name}.tmp"));
    match fs::symlink_metadata(&tmp) {
        Ok(meta) if meta.is_file() => fs::remove_file(&tmp).map_err(|_| StoreError::Io)?,
        Ok(_) => return Err(StoreError::Io),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(StoreError::Io),
    }
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp).map_err(|_| StoreError::Io)?;
        file.write_all(bytes).map_err(|_| StoreError::Io)?;
        file.sync_all().map_err(|_| StoreError::Io)?;
    }
    fs::rename(&tmp, dir.join(name)).map_err(|_| StoreError::Io)?;
    Ok(())
}

fn pins_have_duplicate_ids(pins: &[ModulePin]) -> bool {
    pins.iter()
        .enumerate()
        .any(|(index, pin)| pins[..index].iter().any(|other| other.id() == pin.id()))
}

#[cfg(test)]
mod tests {
    use super::ProfileStore;
    use crate::pin_module;
    use crate::profile::Profile;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn rollback_restores_the_pins_of_the_earlier_version() {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("meldi-rollback-pins-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("root");
        let mut store = ProfileStore::open(&root).expect("store");
        let profile =
            Profile::new("p", "owner", "work", vec!["planner".to_string()]).expect("profile");
        let first = pin_module("search", "1", b"one").expect("first pin");
        store
            .save_with_pins(&profile, std::slice::from_ref(&first), None, None)
            .expect("pin search");
        let second = pin_module("notes", "1", b"two").expect("second pin");
        store
            .save_with_pins(&profile, std::slice::from_ref(&second), None, None)
            .expect("pin notes");
        let before = store.pins("p").expect("pins");
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].id(), "notes");
        store.rollback("p", 1, None).expect("rollback");
        let restored = store.pins("p").expect("restored");
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].id(), "search");
        assert_eq!(restored[0].version(), "1");
        assert_eq!(restored[0].digest(), first.digest());
        let history = store.history("p").expect("history");
        assert_eq!(history.len(), 3);
        assert_eq!(history[1].id(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }
}
