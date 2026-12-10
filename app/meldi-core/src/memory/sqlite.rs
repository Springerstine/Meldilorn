// SPDX-License-Identifier: Apache-2.0 OR MIT

//! SQLite adapter. One database file per profile.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};

use super::{ensure_dir, MemoryError, MemoryMode, MemoryPort, MemoryRow};

pub(crate) struct SqliteDurable {
    root: PathBuf,
    owner_id: [u8; 16],
}

impl SqliteDurable {
    pub(crate) fn new(root: &Path, owner_id: [u8; 16]) -> Self {
        Self {
            root: root.to_path_buf(),
            owner_id,
        }
    }
}

impl MemoryPort for SqliteDurable {
    fn set_mode(&mut self, profile_id: &str, mode: MemoryMode) -> Result<(), MemoryError> {
        let conn = self.connect(profile_id)?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('mode', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![mode_text(mode)],
        )
        .map_err(|_| MemoryError::Store)?;
        Ok(())
    }

    fn mode(&self, profile_id: &str) -> Result<Option<MemoryMode>, MemoryError> {
        let Some(conn) = self.connect_if_present(profile_id)? else {
            return Ok(None);
        };
        let text: Option<String> =
            match conn.query_row("SELECT value FROM meta WHERE key = 'mode'", [], |row| {
                row.get(0)
            }) {
                Ok(text) => Some(text),
                Err(rusqlite::Error::QueryReturnedNoRows) => None,
                Err(_) => return Err(MemoryError::Store),
            };
        match text {
            None => Ok(None),
            Some(text) => Ok(Some(parse_mode(&text)?)),
        }
    }

    fn insert(&mut self, row: &MemoryRow) -> Result<(), MemoryError> {
        let conn = self.connect(row.profile_id())?;
        conn.execute(
            "INSERT INTO memory_row (profile_id, owner_id, scope_name, bytes)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                row.profile_id(),
                row.owner_id().as_slice(),
                row.scope_name(),
                row.bytes()
            ],
        )
        .map_err(|_| MemoryError::Store)?;
        Ok(())
    }

    fn rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError> {
        let Some(conn) = self.connect_if_present(profile_id)? else {
            return Ok(Vec::new());
        };
        let bad: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM memory_row WHERE profile_id = ?1 AND owner_id != ?2",
                params![profile_id, self.owner_id.as_slice()],
                |row| row.get(0),
            )
            .map_err(|_| MemoryError::Store)?;
        if bad != 0 {
            return Err(MemoryError::OwnerMismatch);
        }
        let mut stmt = conn
            .prepare(
                "SELECT profile_id, owner_id, scope_name, bytes
                 FROM memory_row WHERE profile_id = ?1 AND owner_id = ?2",
            )
            .map_err(|_| MemoryError::Store)?;
        let mapped = stmt
            .query_map(params![profile_id, self.owner_id.as_slice()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                ))
            })
            .map_err(|_| MemoryError::Store)?;
        let mut rows = Vec::new();
        for item in mapped {
            let (profile_id, owner_bytes, scope_name, bytes) =
                item.map_err(|_| MemoryError::Store)?;
            let owner_id = owner_bytes
                .try_into()
                .map_err(|_| MemoryError::OwnerMismatch)?;
            rows.push(MemoryRow {
                profile_id,
                owner_id,
                scope_name,
                bytes,
            });
        }
        Ok(rows)
    }

    #[cfg(test)]
    fn stored_row_count(&self, profile_id: &str) -> Result<u64, MemoryError> {
        let Some(conn) = self.connect_if_present(profile_id)? else {
            return Ok(0);
        };
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM memory_row WHERE profile_id = ?1",
                params![profile_id],
                |row| row.get(0),
            )
            .map_err(|_| MemoryError::Store)?;
        u64::try_from(count).map_err(|_| MemoryError::Store)
    }

    #[cfg(test)]
    fn file_contains(&self, profile_id: &str, needle: &[u8]) -> Result<bool, MemoryError> {
        if needle.is_empty() {
            return Err(MemoryError::Store);
        }
        let path = self.db_path(profile_id)?;
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err(MemoryError::Store),
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(MemoryError::Store),
            Ok(_) => {
                let bytes = fs::read(&path).map_err(|_| MemoryError::Store)?;
                Ok(bytes.windows(needle.len()).any(|window| window == needle))
            }
        }
    }
}

impl SqliteDurable {
    fn connect(&self, profile_id: &str) -> Result<Connection, MemoryError> {
        let path = self.db_path(profile_id)?;
        if let Some(parent) = path.parent() {
            if let Some(memory) = parent.parent() {
                ensure_dir(memory)?;
            }
            ensure_dir(parent)?;
        }
        reject_symlink(&path)?;
        precreate_db(&path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let conn = Connection::open_with_flags(&path, flags).map_err(|_| MemoryError::Store)?;
        let _mode: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .map_err(|_| MemoryError::Store)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS memory_row (
                profile_id TEXT NOT NULL,
                owner_id BLOB NOT NULL,
                scope_name TEXT NOT NULL,
                bytes BLOB NOT NULL
            );",
        )
        .map_err(|_| MemoryError::Store)?;
        self.ensure_owner(&conn)?;
        tighten_sidecars(&path)?;
        Ok(conn)
    }

    #[cfg(all(test, unix))]
    pub(crate) fn wal_modes(&self, profile_id: &str) -> Result<(u32, u32, u32, u32), MemoryError> {
        use std::os::unix::fs::PermissionsExt;
        let conn = self.connect(profile_id)?;
        let path = self.db_path(profile_id)?;
        let wal = sidecar_path(&path, "-wal");
        let shm = sidecar_path(&path, "-shm");
        let created = (mode_bits(&wal)?, mode_bits(&shm)?);
        let loose = std::fs::Permissions::from_mode(0o644);
        fs::set_permissions(&wal, loose.clone()).map_err(|_| MemoryError::Store)?;
        fs::set_permissions(&shm, loose).map_err(|_| MemoryError::Store)?;
        tighten_sidecars(&path)?;
        let tightened = (mode_bits(&wal)?, mode_bits(&shm)?);
        drop(conn);
        Ok((created.0, created.1, tightened.0, tightened.1))
    }

    fn connect_if_present(&self, profile_id: &str) -> Result<Option<Connection>, MemoryError> {
        let path = self.db_path(profile_id)?;
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(MemoryError::Store),
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(MemoryError::Store),
            Ok(meta) if !crate::owner_fs::single_link(&meta) => Err(MemoryError::Store),
            Ok(_) => self.connect(profile_id).map(Some),
        }
    }

    fn ensure_owner(&self, conn: &Connection) -> Result<(), MemoryError> {
        let stored: Option<Vec<u8>> =
            match conn.query_row("SELECT value FROM meta WHERE key = 'owner_id'", [], |row| {
                row.get(0)
            }) {
                Ok(bytes) => Some(bytes),
                Err(rusqlite::Error::QueryReturnedNoRows) => None,
                Err(_) => return Err(MemoryError::Store),
            };
        match stored {
            None => {
                conn.execute(
                    "INSERT INTO meta (key, value) VALUES ('owner_id', ?1)",
                    params![self.owner_id.as_slice()],
                )
                .map_err(|_| MemoryError::Store)?;
                Ok(())
            }
            Some(bytes) if bytes.as_slice() == self.owner_id.as_slice() => Ok(()),
            Some(_) => Err(MemoryError::OwnerMismatch),
        }
    }

    fn db_path(&self, profile_id: &str) -> Result<PathBuf, MemoryError> {
        let path = self
            .root
            .join("memory")
            .join(profile_id)
            .join("memory.sqlite");
        absolute_path(&path)
    }
}

fn absolute_path(path: &Path) -> Result<PathBuf, MemoryError> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = std::env::current_dir().map_err(|_| MemoryError::Store)?;
        Ok(cwd.join(path))
    }
}

fn mode_text(mode: MemoryMode) -> &'static str {
    match mode {
        MemoryMode::None => "none",
        MemoryMode::Session => "session",
        MemoryMode::LongTerm => "long-term",
    }
}

fn parse_mode(text: &str) -> Result<MemoryMode, MemoryError> {
    match text {
        "none" => Ok(MemoryMode::None),
        "session" => Ok(MemoryMode::Session),
        "long-term" => Ok(MemoryMode::LongTerm),
        _ => Err(MemoryError::Store),
    }
}

fn reject_symlink(path: &Path) -> Result<(), MemoryError> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(MemoryError::Store),
        Ok(meta) if meta.file_type().is_symlink() => Err(MemoryError::Store),
        Ok(_) => Ok(()),
    }
}

fn precreate_db(path: &Path) -> Result<(), MemoryError> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            crate::owner_fs::create_private_file(path).map_err(|_| MemoryError::Store)?;
            Ok(())
        }
        Err(_) => Err(MemoryError::Store),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(MemoryError::Store),
        Ok(meta) if !crate::owner_fs::single_link(&meta) => Err(MemoryError::Store),
        Ok(_) => {
            let file = crate::owner_fs::open_nofollow(path).map_err(|_| MemoryError::Store)?;
            let meta = file.metadata().map_err(|_| MemoryError::Store)?;
            if meta.file_type().is_symlink()
                || !meta.is_file()
                || !crate::owner_fs::single_link(&meta)
            {
                return Err(MemoryError::Store);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = meta.permissions();
                perms.set_mode(0o600);
                file.set_permissions(perms)
                    .map_err(|_| MemoryError::Store)?;
            }
            Ok(())
        }
    }
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(all(test, unix))]
fn mode_bits(path: &Path) -> Result<u32, MemoryError> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::symlink_metadata(path)
        .map_err(|_| MemoryError::Store)?
        .permissions()
        .mode()
        & 0o777)
}

fn tighten_sidecars(path: &Path) -> Result<(), MemoryError> {
    for suffix in ["-wal", "-shm"] {
        let side = sidecar_path(path, suffix);
        match fs::symlink_metadata(&side) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(MemoryError::Store),
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
                return Err(MemoryError::Store);
            }
            Ok(meta) if !crate::owner_fs::single_link(&meta) => return Err(MemoryError::Store),
            Ok(_) => crate::owner_fs::tighten_file(&side).map_err(|_| MemoryError::Store)?,
        }
    }
    Ok(())
}
