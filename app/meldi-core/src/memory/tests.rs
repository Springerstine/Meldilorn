// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{FakeMemory, MemoryError, MemoryMode, MemoryStore};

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

fn assert_sqlite_modes(root: &Path) {
    let mut store = MemoryStore::open(root).expect("open");
    store.set_mode("none-p", MemoryMode::None).expect("none");
    store.put("none-p", b"none-note").expect("put none");
    assert!(store.query(Some("none-p")).expect("q").is_empty());
    assert_eq!(store.stored_row_count("none-p").expect("count"), 0);
    assert!(!store
        .durable_contains("none-p", b"none-note")
        .expect("file"));

    store
        .set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    store.put("sess-p", b"session-note").expect("put session");
    let live = store.query(Some("sess-p")).expect("live");
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].bytes(), b"session-note");
    assert_eq!(live[0].owner_id(), store.owner_id());
    assert!(!store
        .durable_contains("sess-p", b"session-note")
        .expect("file"));
    store.stop("sess-p").expect("stop");
    assert!(store.query(Some("sess-p")).expect("after stop").is_empty());
    drop(store);

    let store = MemoryStore::open(root).expect("reopen");
    assert!(store.query(Some("sess-p")).expect("next").is_empty());
    assert!(!store
        .durable_contains("sess-p", b"session-note")
        .expect("file"));

    drop(store);
    let mut store = MemoryStore::open(root).expect("long open");
    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("long");
    store.put("long-p", b"kept-note").expect("put long");
    drop(store);
    let store = MemoryStore::open(root).expect("next run");
    let rows = store.query(Some("long-p")).expect("kept");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bytes(), b"kept-note");
    assert_eq!(rows[0].owner_id(), store.owner_id());
    assert_eq!(rows[0].owner_id().len(), 16);
}

fn assert_fake_modes() {
    let mut store = FakeMemory::open();
    store.set_mode("none-p", MemoryMode::None).expect("none");
    store.put("none-p", b"none-note").expect("put none");
    assert!(store.query(Some("none-p")).expect("q").is_empty());
    assert_eq!(store.stored_row_count("none-p").expect("count"), 0);

    store
        .set_mode("sess-p", MemoryMode::Session)
        .expect("session");
    store.put("sess-p", b"session-note").expect("put session");
    assert_eq!(
        store.query(Some("sess-p")).expect("live")[0].bytes(),
        b"session-note"
    );
    assert_eq!(store.stored_row_count("sess-p").expect("count"), 0);
    store.stop("sess-p").expect("stop");
    assert!(store.query(Some("sess-p")).expect("after").is_empty());

    store
        .set_mode("long-p", MemoryMode::LongTerm)
        .expect("long");
    store.put("long-p", b"kept-note").expect("put long");
    let rows = store.query(Some("long-p")).expect("kept");
    assert_eq!(rows[0].bytes(), b"kept-note");
    assert_eq!(rows[0].owner_id().len(), 16);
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
    let mut store = MemoryStore::open(&scratch.root).expect("open");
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

    let mut fake = FakeMemory::open();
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
fn every_memory_row_has_an_owner_id() {
    let scratch = Scratch::new();
    let mut store = MemoryStore::open(&scratch.root).expect("open");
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
    let first = MemoryStore::open(&scratch.root)
        .expect("first")
        .owner_id()
        .to_owned();
    let second = MemoryStore::open(&scratch.root)
        .expect("second")
        .owner_id()
        .to_owned();
    assert_eq!(first, second);
    assert_eq!(first.len(), 16);
    let other = Scratch::new();
    let another = MemoryStore::open(&other.root)
        .expect("other")
        .owner_id()
        .to_owned();
    assert_ne!(first, another);

    let config = scratch.root.join("config").join("owner-id");
    let mut bytes = std::fs::read(&config).expect("config");
    assert_eq!(bytes.len(), 16);
    bytes[0] ^= 0xff;
    std::fs::write(&config, &bytes).expect("flip");
    assert_eq!(
        err_only(MemoryStore::open(&scratch.root), "mismatch"),
        MemoryError::OwnerMismatch
    );

    let source = include_str!("mod.rs");
    assert!(!source.contains("uuid"));
    assert!(!source.contains("UUID"));
}

#[test]
fn read_fails_when_the_owner_id_does_not_match() {
    let scratch = Scratch::new();
    let mut store = MemoryStore::open(&scratch.root).expect("open");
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
    let store = MemoryStore::open(&scratch.root).expect("reopen");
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
    for source in [include_str!("mod.rs"), include_str!("sqlite.rs")] {
        for word in ["std::net", "TcpStream", "TcpListener", "UdpSocket"] {
            assert!(!source.contains(word), "{word}");
        }
    }
}
