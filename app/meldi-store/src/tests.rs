// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use meldi_core::{MemoryError, MemoryMode, MemoryPort, MemoryRow, MemoryStore};

use crate::open;
use crate::sqlite::SqliteDurable;

fn err_only<T, E>(result: Result<T, E>, label: &str) -> E {
    match result {
        Err(err) => err,
        Ok(_) => panic!("{label}"),
    }
}

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::fs::canonicalize(std::env::temp_dir()).expect("temp");
        let root = base.join(format!("meldi-memory-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("scratch");
        Self { root }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn fake_store() -> MemoryStore {
    let owner_id = [9u8; 16];
    MemoryStore::from_port(owner_id, Box::new(FakePort::new(owner_id)))
}

struct FakePort {
    owner_id: [u8; 16],
    modes: BTreeMap<String, MemoryMode>,
    rows: BTreeMap<String, Vec<MemoryRow>>,
}

impl FakePort {
    fn new(owner_id: [u8; 16]) -> Self {
        Self {
            owner_id,
            modes: BTreeMap::new(),
            rows: BTreeMap::new(),
        }
    }
}

impl MemoryPort for FakePort {
    fn set_mode(&mut self, profile_id: &str, mode: MemoryMode) -> Result<(), MemoryError> {
        self.modes.insert(profile_id.to_string(), mode);
        Ok(())
    }

    fn mode(&self, profile_id: &str) -> Result<Option<MemoryMode>, MemoryError> {
        Ok(self.modes.get(profile_id).copied())
    }

    fn insert(&mut self, row: &MemoryRow) -> Result<(), MemoryError> {
        if row.owner_id() != &self.owner_id {
            return Err(MemoryError::OwnerMismatch);
        }
        self.rows
            .entry(row.profile_id().to_string())
            .or_default()
            .push(row.clone());
        Ok(())
    }

    fn rows(&self, profile_id: &str) -> Result<Vec<MemoryRow>, MemoryError> {
        let rows = self.rows.get(profile_id).cloned().unwrap_or_default();
        if rows
            .iter()
            .any(|row| row.owner_id() != &self.owner_id || row.profile_id() != profile_id)
        {
            return Err(MemoryError::OwnerMismatch);
        }
        Ok(rows)
    }

    fn delete_rows(&mut self, profile_id: &str) -> Result<(), MemoryError> {
        if let Some(rows) = self.rows.get(profile_id) {
            if rows
                .iter()
                .any(|row| row.owner_id() != &self.owner_id || row.profile_id() != profile_id)
            {
                return Err(MemoryError::OwnerMismatch);
            }
        }
        self.rows.remove(profile_id);
        Ok(())
    }
}

fn file_has(root: &Path, profile: &str, needle: &[u8]) -> bool {
    let path = root.join("memory").join(profile).join("memory.sqlite");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|err| panic!("memory file {} is missing: {err}", path.display()));
    needle.len() <= bytes.len() && bytes.windows(needle.len()).any(|window| window == needle)
}

fn assert_modes(store: &mut MemoryStore) {
    store.set_mode("none-p", MemoryMode::None).expect("none");
    store.put("none-p", b"none-note").expect("put none");
    assert!(store.query(Some("none-p")).expect("q").is_empty());

    store
        .set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    store.put("sess-p", b"session-note").expect("put session");
    let live = store.query(Some("sess-p")).expect("live");
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].bytes(), b"session-note");
    assert_eq!(live[0].owner_id(), store.owner_id());
    store.stop("sess-p").expect("stop");
    assert!(store.query(Some("sess-p")).expect("after stop").is_empty());

    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("long");
    store.put("long-p", b"kept-note").expect("put long");
    let rows = store.query(Some("long-p")).expect("kept");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bytes(), b"kept-note");
    assert_eq!(rows[0].owner_id().len(), 16);
}

fn assert_sqlite_modes(root: &Path) {
    let mut store = open(root).expect("open");
    assert_modes(&mut store);
    assert!(!file_has(root, "none-p", b"none-note"));
    assert!(!file_has(root, "sess-p", b"session-note"));
    drop(store);

    let store = open(root).expect("reopen");
    assert!(store.query(Some("sess-p")).expect("next").is_empty());
    assert!(!file_has(root, "sess-p", b"session-note"));
    let rows = store.query(Some("long-p")).expect("kept");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bytes(), b"kept-note");
    assert_eq!(rows[0].owner_id(), store.owner_id());
}

fn assert_fake_modes() {
    let mut store = fake_store();
    assert_modes(&mut store);
}

#[test]
fn memory_modes_keep_the_right_rows() {
    let scratch = Scratch::new();
    assert_sqlite_modes(&scratch.root);
    assert_fake_modes();
}

#[test]
fn query_stays_inside_one_profile() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store.set_mode("a", MemoryMode::LongTerm).expect("a");
    store.set_mode("b", MemoryMode::LongTerm).expect("b");
    store.put("a", b"from-a").expect("put a");
    store.put("b", b"from-b").expect("put b");
    let rows = store.query(Some("a")).expect("query");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bytes(), b"from-a");
    assert_eq!(rows[0].profile_id(), "a");
    assert_eq!(
        err_only(store.query(None), "missing"),
        MemoryError::MissingProfileId
    );
    assert_eq!(
        err_only(store.query(Some("")), "empty"),
        MemoryError::MissingProfileId
    );

    let mut fake = fake_store();
    fake.set_mode("a", MemoryMode::LongTerm).expect("a");
    fake.set_mode("b", MemoryMode::LongTerm).expect("b");
    fake.put("a", b"from-a").expect("put a");
    fake.put("b", b"from-b").expect("put b");
    assert_eq!(fake.query(Some("a")).expect("query")[0].bytes(), b"from-a");
    assert_eq!(
        err_only(fake.query(None), "missing"),
        MemoryError::MissingProfileId
    );
}

#[test]
fn sqlite_adapter_keeps_one_file() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("mode");
    store.put("long-p", b"kept-note").expect("put");
    drop(store);
    let path = scratch
        .root
        .join("memory")
        .join("long-p")
        .join("memory.sqlite");
    assert!(path.is_file());
    let store = open(&scratch.root).expect("reopen");
    assert_eq!(
        store.query(Some("long-p")).expect("query")[0].bytes(),
        b"kept-note"
    );
    let core = include_str!("../../meldi-core/src/memory/mod.rs");
    assert!(!core.contains("SqliteDurable"));
    assert!(!core.contains("rusqlite"));
    assert!(core.contains("dyn MemoryPort"));
    let source = include_str!("lib.rs");
    assert_eq!(source.matches("SqliteDurable").count(), 1);
}

#[test]
fn stop_drops_session_notes_only() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("long");
    store.put("long-p", b"kept-note").expect("put long");
    store.stop("long-p").expect("stop long");
    assert_eq!(
        store.query(Some("long-p")).expect("kept")[0].bytes(),
        b"kept-note"
    );
    store
        .set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    store.put("sess-p", b"session-note").expect("put session");
    store.stop("sess-p").expect("stop session");
    assert!(store.query(Some("sess-p")).expect("gone").is_empty());
    assert!(!file_has(&scratch.root, "sess-p", b"session-note"));
    assert_eq!(
        store.query(Some("long-p")).expect("still")[0].bytes(),
        b"kept-note"
    );
    assert_eq!(err_only(store.stop("a/b"), "bad"), MemoryError::BadId);

    let mut fake = fake_store();
    fake.set_mode("long-p", MemoryMode::LongTerm).expect("long");
    fake.put("long-p", b"kept-note").expect("put");
    fake.stop("long-p").expect("stop");
    assert_eq!(
        fake.query(Some("long-p")).expect("kept")[0].bytes(),
        b"kept-note"
    );
    fake.set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    fake.put("sess-p", b"session-note").expect("put");
    fake.stop("sess-p").expect("stop");
    assert!(fake.query(Some("sess-p")).expect("gone").is_empty());
}

#[test]
fn delete_stored_rows_keeps_the_mode() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("long");
    store.put("long-p", b"kept-note").expect("put");
    store
        .set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    store.put("sess-p", b"session-note").expect("put session");
    assert_eq!(store.stored_rows("long-p").expect("stored").len(), 1);
    assert!(store
        .stored_rows("sess-p")
        .expect("session stored")
        .is_empty());
    store.delete_stored("long-p").expect("delete");
    assert!(store.stored_rows("long-p").expect("gone").is_empty());
    assert_eq!(
        store.mode("long-p").expect("mode"),
        Some(MemoryMode::LongTerm)
    );
    assert_eq!(store.query(Some("sess-p")).expect("live").len(), 1);
    assert_eq!(
        err_only(store.stored_rows("a/b"), "bad"),
        MemoryError::BadId
    );

    let mut fake = fake_store();
    fake.set_mode("long-p", MemoryMode::LongTerm).expect("long");
    fake.put("long-p", b"kept-note").expect("put");
    fake.delete_stored("long-p").expect("delete");
    assert!(fake.stored_rows("long-p").expect("gone").is_empty());
    assert_eq!(
        fake.mode("long-p").expect("mode"),
        Some(MemoryMode::LongTerm)
    );
}

#[test]
fn every_memory_row_has_an_owner_id() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    assert_eq!(store.owner_id().len(), 16);
    store.set_mode("p", MemoryMode::LongTerm).expect("mode");
    store.put("p", b"owned").expect("put");
    let rows = store.query(Some("p")).expect("query");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].owner_id(), store.owner_id());
    assert!(!rows[0].owner_id().is_empty());

    store.set_mode("s", MemoryMode::Session).expect("session");
    store.put("s", b"session-owned").expect("put");
    let live = store.query(Some("s")).expect("live");
    assert_eq!(live[0].owner_id(), store.owner_id());
}

#[test]
fn owner_id_is_checked_at_start() {
    let scratch = Scratch::new();
    let first = open(&scratch.root).expect("first").owner_id().to_owned();
    let second = open(&scratch.root).expect("second").owner_id().to_owned();
    assert_eq!(first, second);
    assert_eq!(first.len(), 16);
    let other = Scratch::new();
    let another = open(&other.root).expect("other").owner_id().to_owned();
    assert_ne!(first, another);

    let config = scratch.root.join("config").join("owner-id");
    let mut bytes = std::fs::read(&config).expect("config");
    assert_eq!(bytes.len(), 16);
    bytes[0] ^= 0xff;
    std::fs::write(&config, &bytes).expect("flip");
    assert_eq!(
        err_only(open(&scratch.root), "mismatch"),
        MemoryError::OwnerMismatch
    );

    let source = include_str!("../../meldi-core/src/memory/mod.rs");
    assert!(!source.contains("uuid"));
    assert!(!source.contains("UUID"));
}

#[test]
fn read_fails_when_the_owner_id_does_not_match() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store.set_mode("p", MemoryMode::LongTerm).expect("mode");
    store.put("p", b"owned").expect("put");
    drop(store);
    let path = scratch.root.join("memory").join("p").join("memory.sqlite");
    let conn = rusqlite::Connection::open(&path).expect("db");
    conn.execute(
        "UPDATE meta SET value = ?1 WHERE key = 'owner_id'",
        rusqlite::params![vec![9u8; 16]],
    )
    .expect("update");
    drop(conn);
    let store = open(&scratch.root).expect("reopen");
    assert_eq!(
        err_only(store.query(Some("p")), "owner"),
        MemoryError::OwnerMismatch
    );
}

fn tcp_endpoints(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let _index = parts.next()?;
            let local = parts.next()?;
            let remote = parts.next()?;
            Some(format!("{local} {remote}"))
        })
        .collect()
}

#[test]
fn memory_tests_run_with_no_network() {
    let before = tcp_endpoints(&std::fs::read("/proc/net/tcp").expect("tcp"));
    let before6 = tcp_endpoints(&std::fs::read("/proc/net/tcp6").expect("tcp6"));
    let scratch = Scratch::new();
    assert_sqlite_modes(&scratch.root);
    let mut after = tcp_endpoints(&std::fs::read("/proc/net/tcp").expect("tcp"));
    let mut after6 = tcp_endpoints(&std::fs::read("/proc/net/tcp6").expect("tcp6"));
    let mut before = before;
    let mut before6 = before6;
    before.sort();
    before6.sort();
    after.sort();
    after6.sort();
    assert_eq!(before, after);
    assert_eq!(before6, after6);
    for source in [
        include_str!("../../meldi-core/src/memory/mod.rs"),
        include_str!("sqlite.rs"),
    ] {
        for word in ["std::net", "TcpStream", "TcpListener", "UdpSocket"] {
            assert!(!source.contains(word), "{word}");
        }
    }
}

#[cfg(unix)]
fn perm_bits(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(path)
        .expect("meta")
        .permissions()
        .mode()
        & 0o777
}

#[cfg(unix)]
#[test]
fn memory_files_are_owner_only() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    assert_eq!(perm_bits(&scratch.root.join("config")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("meta")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("config/owner-id")), 0o600);
    assert_eq!(perm_bits(&scratch.root.join("meta/owner-id")), 0o600);
    store.set_mode("p", MemoryMode::LongTerm).expect("mode");
    assert_eq!(perm_bits(&scratch.root.join("memory")), 0o700);
    assert_eq!(perm_bits(&scratch.root.join("memory/p")), 0o700);
    assert_eq!(
        perm_bits(&scratch.root.join("memory/p/memory.sqlite")),
        0o600
    );
}

#[cfg(unix)]
#[test]
fn loose_memory_modes_are_tightened() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store.set_mode("p", MemoryMode::LongTerm).expect("mode");
    store.put("p", b"note").expect("put");
    drop(store);
    let memory = scratch.root.join("memory");
    let profile = scratch.root.join("memory/p");
    let db = scratch.root.join("memory/p/memory.sqlite");
    std::fs::set_permissions(&memory, std::fs::Permissions::from_mode(0o755)).expect("memory");
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o755)).expect("profile");
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).expect("db");
    let mut store = open(&scratch.root).expect("reopen");
    store.put("p", b"again").expect("again");
    assert_eq!(perm_bits(&memory), 0o700);
    assert_eq!(perm_bits(&profile), 0o700);
    assert_eq!(perm_bits(&db), 0o600);
}

#[cfg(unix)]
#[test]
fn symlinked_database_is_refused() {
    let scratch = Scratch::new();
    let store = open(&scratch.root).expect("open");
    drop(store);
    let dir = scratch.root.join("memory").join("p");
    std::fs::create_dir_all(&dir).expect("dir");
    let real = dir.join("real.sqlite");
    std::fs::write(&real, b"not-a-db").expect("real");
    std::os::unix::fs::symlink(&real, dir.join("memory.sqlite")).expect("link");
    let mut store = open(&scratch.root).expect("reopen");
    assert_eq!(
        err_only(store.set_mode("p", MemoryMode::LongTerm), "link"),
        MemoryError::Store
    );
    assert_eq!(std::fs::read(&real).expect("unchanged"), b"not-a-db");
}

#[test]
fn file_colon_root_is_a_path() {
    let n = std::process::id();
    let root = PathBuf::from(format!("file:meldi-mem-{n}"));
    let _ = std::fs::remove_dir_all(&root);
    let mut store = open(&root).expect("open");
    let result = (|| {
        store.set_mode("p", MemoryMode::LongTerm)?;
        store.put("p", b"path-note")?;
        let rows = store.query(Some("p"))?;
        assert_eq!(rows[0].bytes(), b"path-note");
        assert!(root.join("memory/p/memory.sqlite").is_file());
        let source = include_str!("sqlite.rs");
        assert!(!source.contains("SQLITE_OPEN_URI"));
        assert!(source.contains("SQLITE_OPEN_NOFOLLOW"));
        Ok::<(), MemoryError>(())
    })();
    let _ = std::fs::remove_dir_all(&root);
    result.expect("path");
}

#[cfg(unix)]
#[test]
fn symlinked_memory_dir_is_an_error() {
    let scratch = Scratch::new();
    let real = scratch.root.join("memory-real");
    std::fs::create_dir(&real).expect("real");
    std::os::unix::fs::symlink(&real, scratch.root.join("memory")).expect("link");
    let mut store = open(&scratch.root).expect("open");
    assert_eq!(
        err_only(store.set_mode("p", MemoryMode::LongTerm), "memory"),
        MemoryError::Store
    );
}

#[cfg(unix)]
#[test]
fn symlinked_owner_path_is_an_error() {
    let scratch = Scratch::new();
    let store = open(&scratch.root).expect("open");
    drop(store);
    let config = scratch.root.join("config");
    let moved = scratch.root.join("config-real");
    std::fs::rename(&config, &moved).expect("rename");
    std::os::unix::fs::symlink(&moved, &config).expect("link");
    assert_eq!(err_only(open(&scratch.root), "owner"), MemoryError::Store);
}

#[cfg(unix)]
#[test]
fn hard_linked_owner_file_is_an_error() {
    let scratch = Scratch::new();
    let store = open(&scratch.root).expect("open");
    drop(store);
    let owner = scratch.root.join("config/owner-id");
    std::fs::hard_link(&owner, scratch.root.join("config/owner-id-link")).expect("link");
    assert_eq!(err_only(open(&scratch.root), "nlink"), MemoryError::Store);
}

#[cfg(unix)]
#[test]
fn hard_linked_database_is_an_error() {
    let scratch = Scratch::new();
    let mut store = open(&scratch.root).expect("open");
    store.set_mode("p", MemoryMode::LongTerm).expect("mode");
    drop(store);
    let db = scratch.root.join("memory/p/memory.sqlite");
    std::fs::hard_link(&db, scratch.root.join("memory/p/memory-link.sqlite")).expect("link");
    let mut store = open(&scratch.root).expect("reopen");
    assert_eq!(
        err_only(store.put("p", b"note"), "nlink"),
        MemoryError::Store
    );
}

#[cfg(unix)]
#[test]
fn wal_and_shm_are_owner_only() {
    let scratch = Scratch::new();
    let store = open(&scratch.root).expect("open");
    let durable = SqliteDurable::new(&scratch.root, *store.owner_id());
    let (wal, shm, wal_again, shm_again) = durable.wal_modes("p").expect("wal");
    assert_eq!(wal, 0o600);
    assert_eq!(shm, 0o600);
    assert_eq!(wal_again, 0o600);
    assert_eq!(shm_again, 0o600);
}

#[test]
fn parent_dir_component_is_an_error() {
    let scratch = Scratch::new();
    let root = scratch.root.join("a").join("..").join("b");
    assert_eq!(err_only(open(&root), "parent"), MemoryError::Store);
}
