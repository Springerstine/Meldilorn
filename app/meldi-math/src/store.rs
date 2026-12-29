// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Files plus SQLite behind `ProofStorePort`. ADR-0024 accepts D2.
//! Attempt files stay the W-C record. SQLite indexes the same attempts.
//! This store does not open a socket.

use std::path::{Path, PathBuf};

use meldi_core::{CheckResult, ModuleProofStore, ProofError, ProofStorePort, ProofVerdict};
use rusqlite::{params, Connection};

use crate::fs_priv::{
    ensure_private_dir, open_nofollow, path_present, precreate_private, refuse_symlink,
    set_file_mode,
};

/// SQLite index may grow to this many bytes. Growth past the cap fails closed.
const SQLITE_MAX: u64 = 8_388_608;

/// Module store: files in the work folder, plus one SQLite index.
pub struct SqliteProofStore {
    files: ModuleProofStore,
    db_path: PathBuf,
}

impl SqliteProofStore {
    /// Open the file store and the SQLite index under `root`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ProofError> {
        ensure_private_dir(root.as_ref())?;
        let files = ModuleProofStore::open(root.as_ref())?;
        let db_path = files.root().join("proofs.sqlite");
        refuse_symlink(&db_path)?;
        guard_sqlite_sidecars(&db_path)?;
        let store = Self { files, db_path };
        store.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS attempts (
                    goal_hash TEXT NOT NULL,
                    candidate_hash TEXT NOT NULL,
                    verdict TEXT NOT NULL,
                    exit_status INTEGER NOT NULL,
                    record TEXT NOT NULL
                );",
            )
            .map_err(|_| ProofError::NotProved)
        })?;
        set_file_mode(&store.db_path)?;
        Ok(store)
    }

    fn with_conn<T>(
        &self,
        op: impl FnOnce(&Connection) -> Result<T, ProofError>,
    ) -> Result<T, ProofError> {
        refuse_symlink(&self.db_path)?;
        guard_sqlite_sidecars(&self.db_path)?;
        open_nofollow(&self.db_path)?;
        sqlite_len_ok(&self.db_path)?;
        let conn = Connection::open(&self.db_path).map_err(|_| ProofError::NotProved)?;
        let result = op(&conn)?;
        set_file_mode(&self.db_path)?;
        sqlite_len_ok(&self.db_path)?;
        guard_sqlite_sidecars(&self.db_path)?;
        Ok(result)
    }
}

impl ProofStorePort for SqliteProofStore {
    fn save_attempt(&mut self, goal_hash: &str, record: &CheckResult) -> Result<(), ProofError> {
        self.files.save_attempt(goal_hash, record)?;
        let encoded = encode_index(record);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO attempts (goal_hash, candidate_hash, verdict, exit_status, record)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    goal_hash,
                    record.candidate_hash,
                    verdict_name(record.verdict),
                    record.exit_status,
                    encoded
                ],
            )
            .map_err(|_| ProofError::NotProved)?;
            Ok(())
        })
    }

    fn load_attempts(&self, goal_hash: &str) -> Result<Vec<CheckResult>, ProofError> {
        let from_files = self.files.load_attempts(goal_hash)?;
        let from_sql = self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT record FROM attempts WHERE goal_hash = ?1 ORDER BY rowid")
                .map_err(|_| ProofError::NotProved)?;
            let rows = stmt
                .query_map(params![goal_hash], |row| row.get::<_, String>(0))
                .map_err(|_| ProofError::NotProved)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|_| ProofError::NotProved)?);
            }
            Ok(out)
        })?;
        if from_sql.len() != from_files.len() {
            return Err(ProofError::NotProved);
        }
        Ok(from_files)
    }
}

fn sqlite_sidecar(db: &Path, suffix: &str) -> PathBuf {
    let mut name = db.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn guard_sqlite_sidecars(db: &Path) -> Result<(), ProofError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let path = sqlite_sidecar(db, suffix);
        refuse_symlink(&path)?;
        if path_present(&path)? {
            open_nofollow(&path)?;
            set_file_mode(&path)?;
        } else {
            precreate_private(&path)?;
        }
    }
    Ok(())
}

fn sqlite_len_ok(path: &Path) -> Result<(), ProofError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ProofError::NotProved),
        Ok(meta) if meta.len() > SQLITE_MAX => Err(ProofError::NotProved),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(ProofError::NotProved),
    }
}

fn verdict_name(verdict: ProofVerdict) -> &'static str {
    match verdict {
        ProofVerdict::Proved => "not-proved",
        ProofVerdict::NotProved => "not-proved",
        ProofVerdict::Timeout => "timeout",
        ProofVerdict::Error => "error",
    }
}

fn encode_index(record: &CheckResult) -> String {
    format!(
        "{}:{}:{}",
        record.goal_hash, record.candidate_hash, record.exit_status
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use meldi_core::proof_hash_hex;
    use std::fs;

    fn sample(goal: &str) -> CheckResult {
        CheckResult {
            verdict: ProofVerdict::NotProved,
            goal_hash: proof_hash_hex(goal),
            candidate_hash: proof_hash_hex("candidate"),
            exit_status: 1,
            messages: "err".to_string(),
            axioms: Vec::new(),
            has_sorry: false,
            lean_toolchain: "unobtained".to_string(),
            mathlib_commit: "unobtained".to_string(),
            image_digest: "sha256:00".to_string(),
            comparator_paranoid: false,
            axiom_report: false,
        }
    }

    #[test]
    fn sqlite_and_files_round_trip() {
        let dir = std::env::temp_dir().join(format!("meldi-math-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut store = SqliteProofStore::open(&dir).expect("open");
        let goal = "True";
        let record = sample(goal);
        store
            .save_attempt(&record.goal_hash, &record)
            .expect("save");
        let loaded = store.load_attempts(&record.goal_hash).expect("load");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].candidate_hash, record.candidate_hash);
        assert!(dir.join("proofs.sqlite").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_wal_is_refused() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("meldi-math-store-wal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let target = dir.join("outside");
        fs::write(&target, b"x").expect("target");
        symlink(&target, dir.join("proofs.sqlite-wal")).expect("link");
        assert_eq!(
            SqliteProofStore::open(&dir).err(),
            Some(ProofError::NotProved)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
