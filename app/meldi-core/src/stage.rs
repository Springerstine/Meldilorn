// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Private staging copy. This module is the domain.
//! It reads a checked grant and decides the copy, the limit, and the sweep.
//! A passed check returns a read-only mount plan. A failed check returns no plan.
//! The product file calls sit in the `meldi-store` adapter.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::grant::OpenedGrant;
use crate::stage_fs::{unlink_staged, StdStageFs};

/// A staging check failed, or the copy is above the caller limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageError {
    /// A check other than the size limit failed.
    /// The cause can be a symlink, a second link, a directory, a missing mode, or an I/O error.
    /// The variant is opaque on purpose. The text must not carry a path or a file name.
    Failed,
    TooLarge,
}

impl std::fmt::Display for StageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StageError::Failed => formatter.write_str("staging check failed"),
            StageError::TooLarge => formatter.write_str("staged copy is above the size limit"),
        }
    }
}

impl std::error::Error for StageError {}

pub enum NodeKind {
    Missing,
    Symlink,
    Directory,
    File { single_link: bool },
    Other,
}

pub trait StageFs {
    fn kind(&self, path: &Path) -> Result<NodeKind, StageError>;
    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, StageError>;
    fn remove(&self, path: &Path) -> Result<(), StageError>;
    fn remove_dir(&self, path: &Path) -> Result<(), StageError>;
    fn ensure_dir(&self, dir: &Path) -> Result<(), StageError>;
    fn tighten_dir(&self, dir: &Path) -> Result<(), StageError>;
    fn tighten_file(&self, path: &Path) -> Result<(), StageError>;
    fn fsync_dir(&self, dir: &Path) -> Result<(), StageError>;
    fn create_private(&self, path: &Path) -> Result<File, StageError>;
    fn source_len(&self, file: &File) -> Result<u64, StageError>;
    fn private_mode(&self, path: &Path) -> Result<(), StageError>;
    fn new_name(&self) -> Result<String, StageError>;
    fn new_id(&self) -> Result<String, StageError>;
    fn try_lock(&self, path: &Path) -> Result<Option<File>, StageError>;
    #[cfg(target_os = "linux")]
    fn runtime_base_ok(&self, path: &Path) -> bool;
}

/// A staged file. Drop deletes it.
pub struct StagedCopy {
    path: PathBuf,
}

impl StagedCopy {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StagedCopy {
    fn drop(&mut self) {
        unlink_staged(&self.path);
    }
}

struct HeldInstance {
    root: PathBuf,
    dir: PathBuf,
    _lock: File,
}

static INSTANCES: Mutex<Vec<HeldInstance>> = Mutex::new(Vec::new());

/// The owner data directory. Profile files and memory files will use this same root.
/// The path comes from `XDG_DATA_HOME` or the home data directory.
/// A relative path is an error. This function does not use a source-tree path.
pub fn owner_data_dir() -> Result<PathBuf, StageError> {
    owner_data_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn owner_data_dir_from(
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Result<PathBuf, StageError> {
    if let Some(xdg) = xdg.filter(|value| !value.is_empty()) {
        let path = PathBuf::from(xdg);
        if !path.is_absolute() {
            return Err(StageError::Failed);
        }
        return Ok(path.join("meldilorn"));
    }
    let Some(home) = home else {
        return Err(StageError::Failed);
    };
    let home = PathBuf::from(home);
    if !home.is_absolute() {
        return Err(StageError::Failed);
    }
    #[cfg(target_os = "macos")]
    {
        return Ok(home
            .join("Library")
            .join("Application Support")
            .join("meldilorn"));
    }
    #[cfg(not(target_os = "macos"))]
    Ok(home.join(".local").join("share").join("meldilorn"))
}

/// The staging directory for this process.
/// On Linux, `$XDG_RUNTIME_DIR/meldilorn/staging` wins when that runtime
/// directory is set, absolute, and owner-only. Otherwise the directory is
/// `staging` under the owner data directory.
pub fn staging_dir() -> Result<PathBuf, StageError> {
    staging_dir_from(
        std::env::var_os("XDG_RUNTIME_DIR"),
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("HOME"),
    )
}

fn staging_dir_from(
    runtime: Option<std::ffi::OsString>,
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Result<PathBuf, StageError> {
    if let Some(dir) = runtime_staging(&runtime) {
        return Ok(dir);
    }
    Ok(owner_data_dir_from(xdg, home)?.join("staging"))
}

fn runtime_staging(runtime: &Option<std::ffi::OsString>) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let raw = runtime.as_ref()?;
        if raw.is_empty() {
            return None;
        }
        let base = PathBuf::from(raw);
        if !base.is_absolute() || !StdStageFs.runtime_base_ok(&base) {
            return None;
        }
        Some(base.join("meldilorn").join("staging"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = runtime;
        None
    }
}

/// Create `dir` at mode `0o700` and sweep stale staged files.
/// A symlink on that path is an error.
pub fn init_staging(dir: &Path) -> Result<(), StageError> {
    let fs = StdStageFs;
    fs.ensure_dir(dir)?;
    startup_sweep(dir)
}

#[cfg(test)]
pub(crate) fn app_init(staging_dir: &Path) -> Result<(), StageError> {
    startup_sweep(staging_dir)
}

/// Delete stale regular files. A live `StagedCopy` stays.
/// A symlink, a directory, or a file with more than one link is an error.
/// This function deletes nothing in that case.
pub fn startup_sweep(dir: &Path) -> Result<(), StageError> {
    sweep_with(&StdStageFs, dir)
}

/// Copy bytes from the checked grant into a new owner-only file.
/// This function does not sweep. The caller passes `max_bytes`.
pub fn stage_checked_fd(
    source: &OpenedGrant,
    dir: &Path,
    max_bytes: u64,
) -> Result<StagedCopy, StageError> {
    stage_with(&StdStageFs, source, dir, max_bytes)
}

/// Copy through the host adapter. The shell passes the store adapter.
pub fn stage_with_port(
    fs: &dyn StageFs,
    source: &OpenedGrant,
    dir: &Path,
    max_bytes: u64,
) -> Result<StagedCopy, StageError> {
    stage_with(fs, source, dir, max_bytes)
}

/// Create the directory and sweep through the host adapter.
pub fn init_with(fs: &dyn StageFs, dir: &Path) -> Result<(), StageError> {
    fs.ensure_dir(dir)?;
    sweep_with(fs, dir)
}

/// Sweep through the host adapter.
pub fn sweep_with_port(fs: &dyn StageFs, dir: &Path) -> Result<(), StageError> {
    sweep_with(fs, dir)
}

/// A read-only mount plan for a staged file that still passes every check.
/// A failed check returns an error and no plan.
pub fn staged_mount_plan(
    staged: &StagedCopy,
    guest: &str,
) -> Result<crate::hold::PathHoldPlan, StageError> {
    file_protected(staged.path())?;
    let host = staged.path().to_str().ok_or(StageError::Failed)?;
    crate::hold::plan_staged_mount(host, guest).map_err(|_| StageError::Failed)
}

fn file_protected(path: &Path) -> Result<(), StageError> {
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(StageError::Failed)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let file = crate::owner_fs::open_nofollow(path).map_err(|_| StageError::Failed)?;
        let meta = file.metadata().map_err(|_| StageError::Failed)?;
        if meta.file_type().is_symlink() || !meta.is_file() || !crate::owner_fs::single_link(&meta)
        {
            return Err(StageError::Failed);
        }
        let mode = meta.permissions().mode() & 0o777;
        if mode != 0o600 && mode != 0o400 {
            return Err(StageError::Failed);
        }
        let parent = path.parent().ok_or(StageError::Failed)?;
        let parent_meta = std::fs::symlink_metadata(parent).map_err(|_| StageError::Failed)?;
        if parent_meta.file_type().is_symlink()
            || !parent_meta.is_dir()
            || meta.uid() != parent_meta.uid()
        {
            return Err(StageError::Failed);
        }
        #[cfg(target_os = "linux")]
        {
            let euid = linux_euid().ok_or(StageError::Failed)?;
            if meta.uid() != euid {
                return Err(StageError::Failed);
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn linux_euid() -> Option<u32> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let _real = parts.next()?;
        return parts.next()?.parse().ok();
    }
    None
}

struct Reaped {
    lock: File,
    dir: PathBuf,
    files: Vec<PathBuf>,
}

#[cfg(test)]
static HOLD_HOOK: Mutex<Option<fn(&Path)>> = Mutex::new(None);

#[cfg(test)]
fn note_hold(dir: &Path) {
    let guard = HOLD_HOOK.lock().expect("hold hook");
    if let Some(hook) = *guard {
        hook(dir);
    }
}

#[cfg(not(test))]
fn note_hold(_dir: &Path) {}

fn sweep_with(fs: &dyn StageFs, dir: &Path) -> Result<(), StageError> {
    match fs.kind(dir)? {
        NodeKind::Missing => return Ok(()),
        NodeKind::Directory => {}
        NodeKind::Symlink | NodeKind::File { .. } | NodeKind::Other => {
            return Err(StageError::Failed);
        }
    }
    let ours = our_instance_dir(dir)?;
    let entries = fs.list(dir)?;
    let mut reaped = Vec::new();
    let mut top_level = Vec::new();
    let mut tighten = Vec::new();
    for path in entries {
        match fs.kind(&path)? {
            NodeKind::Symlink => return Err(StageError::Failed),
            NodeKind::File { single_link: true } if is_staged_name(&path) => top_level.push(path),
            NodeKind::File { single_link: false } if is_staged_name(&path) => {
                return Err(StageError::Failed);
            }
            NodeKind::Directory => {
                if ours.as_ref() == Some(&path) {
                    collect_owned(&mut tighten, fs, &path)?;
                } else if let Some(item) = lock_instance(fs, &path)? {
                    reaped.push(item);
                }
            }
            NodeKind::Missing | NodeKind::File { .. } | NodeKind::Other => {}
        }
    }
    for path in tighten {
        fs.tighten_file(&path)?;
    }
    for path in top_level {
        fs.remove(&path)?;
    }
    for item in reaped {
        reap(fs, item)?;
    }
    fs.tighten_dir(dir)?;
    fs.fsync_dir(dir)
}

fn reap(fs: &dyn StageFs, item: Reaped) -> Result<(), StageError> {
    note_hold(&item.dir);
    for path in &item.files {
        fs.remove(path)?;
    }
    fs.remove(&item.dir.join("lock"))?;
    fs.remove_dir(&item.dir)?;
    // Close the lock file before the directory goes away.
    // On wasm the file stub does not implement Drop.
    #[cfg_attr(target_arch = "wasm32", allow(clippy::drop_non_drop))]
    drop(item.lock);
    Ok(())
}

fn our_instance_dir(root: &Path) -> Result<Option<PathBuf>, StageError> {
    let guard = INSTANCES.lock().map_err(|_| StageError::Failed)?;
    Ok(guard
        .iter()
        .find(|held| held.root == root)
        .map(|held| held.dir.clone()))
}

fn collect_owned(
    tighten: &mut Vec<PathBuf>,
    fs: &dyn StageFs,
    dir: &Path,
) -> Result<(), StageError> {
    for path in fs.list(dir)? {
        if !is_staged_name(&path) {
            continue;
        }
        match fs.kind(&path)? {
            NodeKind::File { single_link: true } => tighten.push(path),
            NodeKind::File { single_link: false } | NodeKind::Symlink => {
                return Err(StageError::Failed);
            }
            NodeKind::Missing | NodeKind::Directory | NodeKind::Other => {}
        }
    }
    Ok(())
}

fn lock_instance(fs: &dyn StageFs, dir: &Path) -> Result<Option<Reaped>, StageError> {
    let Some(lock) = fs.try_lock(&dir.join("lock"))? else {
        return Ok(None);
    };
    let mut files = Vec::new();
    for path in fs.list(dir)? {
        if !is_staged_name(&path) {
            continue;
        }
        match fs.kind(&path)? {
            NodeKind::File { single_link: true } => files.push(path),
            NodeKind::File { single_link: false } | NodeKind::Symlink => {
                return Err(StageError::Failed);
            }
            NodeKind::Missing | NodeKind::Directory | NodeKind::Other => {}
        }
    }
    Ok(Some(Reaped {
        lock,
        dir: dir.to_path_buf(),
        files,
    }))
}

fn is_staged_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let Some(rest) = name.strip_prefix("staged-") else {
        return false;
    };
    rest.len() == 32 && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn instance_dir(fs: &dyn StageFs, root: &Path) -> Result<PathBuf, StageError> {
    let mut guard = INSTANCES.lock().map_err(|_| StageError::Failed)?;
    if let Some(held) = guard.iter().find(|held| held.root == root) {
        return Ok(held.dir.clone());
    }
    let dir = root.join(fs.new_id()?);
    fs.ensure_dir(&dir)?;
    let lock = fs.create_private(&dir.join("lock"))?;
    lock.try_lock().map_err(|_| StageError::Failed)?;
    guard.push(HeldInstance {
        root: root.to_path_buf(),
        dir: dir.clone(),
        _lock: lock,
    });
    Ok(dir)
}

fn stage_with(
    fs: &dyn StageFs,
    source: &OpenedGrant,
    dir: &Path,
    max_bytes: u64,
) -> Result<StagedCopy, StageError> {
    fs.ensure_dir(dir)?;
    let source_file = source.file().try_clone().map_err(|_| StageError::Failed)?;
    let len = fs.source_len(&source_file)?;
    if len > max_bytes {
        return Err(StageError::TooLarge);
    }
    let inst = instance_dir(fs, dir)?;
    let path = inst.join(fs.new_name()?);
    let mut created = CreatedFile {
        path: path.clone(),
        armed: true,
    };
    {
        let mut file = fs.create_private(&path)?;
        copy_from_start(&source_file, &mut file, max_bytes)?;
    }
    fs.private_mode(&path)?;
    file_protected(&path)?;
    fs.fsync_dir(&inst)?;
    created.armed = false;
    Ok(StagedCopy { path })
}

struct CreatedFile {
    path: PathBuf,
    armed: bool,
}

impl Drop for CreatedFile {
    fn drop(&mut self) {
        if self.armed {
            unlink_staged(&self.path);
        }
    }
}

/// Copy from byte 0.
/// The read is positional. It does not move the shared file offset.
/// Two copies of one fd do not race that offset.
fn copy_from_start(source: &File, dest: &mut File, max_bytes: u64) -> Result<(), StageError> {
    #[cfg(not(unix))]
    {
        let _ = (source, dest, max_bytes);
        Err(StageError::Failed)
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::FileExt;
        let mut buf = [0u8; 8192];
        let mut offset = 0u64;
        let mut total = 0u64;
        loop {
            let read = source
                .read_at(&mut buf, offset)
                .map_err(|_| StageError::Failed)?;
            if read == 0 {
                return Ok(());
            }
            let read = read as u64;
            let next = total.checked_add(read).ok_or(StageError::TooLarge)?;
            if next > max_bytes {
                return Err(StageError::TooLarge);
            }
            dest.write_all(&buf[..read as usize])
                .map_err(|_| StageError::Failed)?;
            offset = offset.checked_add(read).ok_or(StageError::TooLarge)?;
            total = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{stage_checked_fd, startup_sweep, StageError};
    use crate::grant::OpenedGrant;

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
            let root = base.join(format!("meldi-stage-{nanos}-{n}"));
            std::fs::create_dir_all(&root).expect("scratch");
            Self { root }
        }

        fn dir(&self) -> PathBuf {
            self.root.join("staging")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn grant(path: &std::path::Path) -> OpenedGrant {
        let file = std::fs::File::open(path).expect("open");
        OpenedGrant::from_checked_file(file)
    }

    #[cfg(unix)]
    fn perm_bits(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::symlink_metadata(path)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn copy_uses_the_fd_and_drop_deletes_it() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"checked-bytes").expect("source");
        let source = grant(&source_path);
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        assert_eq!(
            std::fs::read(staged.path()).expect("staged"),
            b"checked-bytes"
        );
        #[cfg(unix)]
        {
            assert_eq!(perm_bits(&scratch.dir()), 0o700);
            assert_eq!(perm_bits(staged.path()), 0o600);
        }
        let path = staged.path().to_path_buf();
        drop(staged);
        assert!(!path.exists());
    }

    #[test]
    fn source_edit_after_the_copy_is_not_in_the_staged_file() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"one").expect("source");
        let source = grant(&source_path);
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        let mut writer = std::fs::OpenOptions::new()
            .append(true)
            .open(&source_path)
            .expect("append");
        writer.write_all(b"-two").expect("edit");
        assert_eq!(std::fs::read(staged.path()).expect("staged"), b"one");
        assert_eq!(std::fs::read(&source_path).expect("source"), b"one-two");
    }

    #[test]
    fn size_limit_deletes_the_partial_file() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"abcdef").expect("source");
        let source = grant(&source_path);
        let err = match stage_checked_fd(&source, &scratch.dir(), 3) {
            Err(err) => err,
            Ok(_) => panic!("limit"),
        };
        assert_eq!(err, StageError::TooLarge);
        let left = std::fs::read_dir(scratch.dir()).expect("dir");
        assert_eq!(left.count(), 0);
    }

    #[test]
    fn startup_sweep_deletes_a_stale_file() {
        let scratch = Scratch::new();
        let dir = scratch.dir();
        std::fs::create_dir(&dir).expect("dir");
        let inst = dir.join("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        std::fs::create_dir(&inst).expect("inst");
        std::fs::File::create(inst.join("lock")).expect("lock");
        let stale = inst.join("staged-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        std::fs::write(&stale, b"left").expect("stale");
        let old = dir.join("staged-cccccccccccccccccccccccccccccccc");
        std::fs::write(&old, b"old").expect("old");
        super::app_init(&dir).expect("init");
        assert!(!stale.exists());
        assert!(!inst.exists());
        assert!(!old.exists());
        #[cfg(unix)]
        assert_eq!(perm_bits(&dir), 0o700);
    }

    #[test]
    fn owner_data_dir_is_under_the_home_data_root() {
        let home = std::ffi::OsString::from("/home/owner");
        let dir = super::owner_data_dir_from(None, Some(home)).expect("home");
        #[cfg(target_os = "macos")]
        let expected =
            std::path::PathBuf::from("/home/owner/Library/Application Support/meldilorn");
        #[cfg(not(target_os = "macos"))]
        let expected = std::path::PathBuf::from("/home/owner/.local/share/meldilorn");
        assert_eq!(dir, expected);
        let relative = std::ffi::OsString::from("relative");
        assert!(super::owner_data_dir_from(Some(relative), None).is_err());
        let empty = std::ffi::OsString::from("");
        let home = std::ffi::OsString::from("/home/owner");
        let from_empty = super::owner_data_dir_from(Some(empty), Some(home)).expect("empty");
        assert_eq!(from_empty, expected);
    }

    #[cfg(unix)]
    #[test]
    fn sweep_holds_the_lock_until_the_dir_is_gone() {
        let scratch = Scratch::new();
        let dir = scratch.dir();
        std::fs::create_dir(&dir).expect("dir");
        let inst = dir.join("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        std::fs::create_dir(&inst).expect("inst");
        std::fs::File::create(inst.join("lock")).expect("lock");
        let stale = inst.join("staged-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        std::fs::write(&stale, b"x").expect("stale");
        struct ClearHook;
        impl Drop for ClearHook {
            fn drop(&mut self) {
                if let Ok(mut hook) = super::HOLD_HOOK.lock() {
                    *hook = None;
                }
            }
        }
        let _clear = ClearHook;
        {
            let mut hook = super::HOLD_HOOK.lock().expect("hook");
            *hook = Some(|path| {
                let second = crate::stage_fs::try_lock_file(&path.join("lock")).expect("try");
                assert!(second.is_none());
                assert!(path
                    .join("staged-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
                    .is_file());
            });
        }
        startup_sweep(&dir).expect("sweep");
        assert!(!inst.exists());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_before_the_leaf_is_an_error() {
        let scratch = Scratch::new();
        let real = scratch.root.join("real");
        std::fs::create_dir(&real).expect("real");
        let link = scratch.root.join("link");
        std::os::unix::fs::symlink(&real, &link).expect("link");
        let err = crate::owner_fs::ensure_owner_dir(&link.join("child"));
        assert!(err.is_err());
        assert!(!real.join("child").exists());
    }

    #[cfg(unix)]
    #[test]
    fn loose_staging_modes_are_tightened() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new();
        let dir = scratch.dir();
        std::fs::create_dir(&dir).expect("dir");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("loose dir");
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"mode").expect("source");
        let source = grant(&source_path);
        let staged = stage_checked_fd(&source, &dir, 64).expect("stage");
        assert_eq!(perm_bits(&dir), 0o700);
        assert_eq!(perm_bits(staged.path()), 0o600);
        std::fs::set_permissions(staged.path(), std::fs::Permissions::from_mode(0o644))
            .expect("loose file");
        startup_sweep(&dir).expect("sweep");
        assert_eq!(perm_bits(&dir), 0o700);
        assert_eq!(perm_bits(staged.path()), 0o600);
    }

    #[test]
    fn two_live_copies_survive_a_stage_call_and_the_sweep() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"live").expect("source");
        let source = grant(&source_path);
        let first = stage_checked_fd(&source, &scratch.dir(), 64).expect("first");
        let second = stage_checked_fd(&source, &scratch.dir(), 64).expect("second");
        let third = stage_checked_fd(&source, &scratch.dir(), 64).expect("third");
        assert!(first.path().is_file());
        assert!(second.path().is_file());
        let dead = scratch.dir().join("cccccccccccccccccccccccccccccccc");
        std::fs::create_dir(&dead).expect("dead");
        std::fs::File::create(dead.join("lock")).expect("lock");
        let stale = dead.join("staged-dddddddddddddddddddddddddddddddd");
        std::fs::write(&stale, b"old").expect("stale");
        startup_sweep(&scratch.dir()).expect("sweep");
        assert!(first.path().is_file());
        assert!(second.path().is_file());
        assert!(third.path().is_file());
        assert!(!stale.exists());
        assert_eq!(std::fs::read(first.path()).expect("bytes"), b"live");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_in_the_staging_dir_fails_closed() {
        let scratch = Scratch::new();
        let dir = scratch.dir();
        std::fs::create_dir(&dir).expect("dir");
        let outside = scratch.root.join("outside");
        std::fs::write(&outside, b"secret").expect("outside");
        std::os::unix::fs::symlink(&outside, dir.join("staged-link")).expect("link");
        let err = match startup_sweep(&dir) {
            Err(err) => err,
            Ok(()) => panic!("symlink"),
        };
        assert_eq!(err, StageError::Failed);
        assert_eq!(std::fs::read(&outside).expect("untouched"), b"secret");
        assert!(dir.join("staged-link").symlink_metadata().is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_staging_dir_is_an_error() {
        let scratch = Scratch::new();
        let real = scratch.root.join("real-staging");
        std::fs::create_dir(&real).expect("real");
        let link = scratch.dir();
        std::os::unix::fs::symlink(&real, &link).expect("link");
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = grant(&source_path);
        let err = match stage_checked_fd(&source, &link, 64) {
            Err(err) => err,
            Ok(_) => panic!("dir link"),
        };
        assert_eq!(err, StageError::Failed);
        let entries = std::fs::read_dir(&real).expect("real");
        assert_eq!(entries.count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn hard_linked_source_is_refused() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        std::fs::hard_link(&source_path, scratch.root.join("source-link")).expect("link");
        let source = grant(&source_path);
        let err = match stage_checked_fd(&source, &scratch.dir(), 64) {
            Err(err) => err,
            Ok(_) => panic!("nlink"),
        };
        assert_eq!(err, StageError::Failed);
        assert!(
            !scratch.dir().exists() || std::fs::read_dir(scratch.dir()).expect("dir").count() == 0
        );
    }

    #[test]
    fn held_instance_keeps_its_staged_file() {
        let scratch = Scratch::new();
        let dir = scratch.dir();
        let nested = dir.join("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
        std::fs::create_dir_all(&nested).expect("nested");
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(nested.join("lock"))
            .expect("lock");
        lock.try_lock().expect("hold");
        let stale = nested.join("staged-ffffffffffffffffffffffffffffffff");
        std::fs::write(&stale, b"keep").expect("stale");
        startup_sweep(&dir).expect("sweep");
        assert!(stale.is_file());
        assert_eq!(std::fs::read(&stale).expect("bytes"), b"keep");
        drop(lock);
    }

    #[cfg(unix)]
    #[test]
    fn hard_linked_staged_file_fails_the_next_sweep() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = grant(&source_path);
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        std::fs::hard_link(staged.path(), scratch.dir().join("extra")).expect("link");
        let err = startup_sweep(&scratch.dir()).expect_err("nlink");
        assert_eq!(err, StageError::Failed);
        assert!(staged.path().is_file());
    }

    #[test]
    fn a_directory_fd_fails_and_writes_no_file() {
        let scratch = Scratch::new();
        let source =
            OpenedGrant::from_checked_file(std::fs::File::open(&scratch.root).expect("dir fd"));
        let err = match stage_checked_fd(&source, &scratch.dir(), 64) {
            Err(err) => err,
            Ok(_) => panic!("dir"),
        };
        assert_eq!(err, StageError::Failed);
        let entries = std::fs::read_dir(scratch.dir()).expect("dir");
        assert_eq!(entries.count(), 0);
    }

    #[test]
    fn the_copy_starts_at_the_beginning_of_the_fd() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"abcdef").expect("source");
        let mut source =
            OpenedGrant::from_checked_file(std::fs::File::open(&source_path).expect("open"));
        source.file_mut().seek(SeekFrom::Start(3)).expect("seek");
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        assert_eq!(std::fs::read(staged.path()).expect("staged"), b"abcdef");
        assert_eq!(source.file_mut().stream_position().expect("pos"), 3);
    }

    #[test]
    fn a_staged_file_has_a_read_only_mount_plan_and_a_failed_check_has_none() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = grant(&source_path);
        let started = std::time::Instant::now();
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        let elapsed_us = started.elapsed().as_micros();
        let plan = super::staged_mount_plan(&staged, "/granted/ok.txt").expect("plan");
        assert!(plan.holds_granted_path_read_only());
        assert_eq!(plan.host_file(), staged.path().to_str().expect("utf8"));
        assert!(plan.args().iter().any(|arg| arg.contains("readonly")));
        let err = match crate::hold::bind_checked_fd(
            crate::hold::plan_granted_path(
                crate::hold::SandboxTier::Container,
                "/var/grant/ok.txt",
                "/granted/ok.txt",
            )
            .expect("plan"),
            source.file(),
        ) {
            Err(err) => err,
            Ok(_) => panic!("fd bind"),
        };
        assert_eq!(err, crate::hold::HoldError::NoHandoff);
        assert!(super::staged_mount_plan(&staged, "relative").is_err());
        drop(staged);
        let big = scratch.root.join("big.txt");
        std::fs::write(&big, b"abcdef").expect("big");
        let source = grant(&big);
        assert!(stage_checked_fd(&source, &scratch.dir(), 3).is_err());
        eprintln!("measured_stage_copy_us={elapsed_us}");
    }

    #[test]
    fn drop_deletes_the_staged_file_on_unwind() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = grant(&source_path);
        let saved = std::sync::Arc::new(std::sync::Mutex::new(std::path::PathBuf::new()));
        let slot = saved.clone();
        let dir = scratch.dir();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let staged = stage_checked_fd(&source, &dir, 64).expect("stage");
            *slot.lock().expect("path") = staged.path().to_path_buf();
            panic!("unwind");
        }));
        assert!(caught.is_err());
        let path = saved.lock().expect("path").clone();
        assert!(!path.as_os_str().is_empty());
        assert!(!path.exists());
    }

    #[test]
    fn a_denied_or_missing_grant_does_not_open() {
        use crate::grant::{Approval, Core, CoreDeny, CoreError, FileRule, GrantId, Manifest};
        let manifest = Manifest::new(vec![FileRule {
            path: "/granted/source.txt".to_string(),
            read: true,
            write: false,
        }])
        .expect("manifest");
        let mut core = Core::new(manifest);
        let id = core
            .record_read(Approval::Deny, "/granted/source.txt", "/tmp/source.txt")
            .expect("record");
        let err = match core.open_checked_read(id, "/tmp/source.txt") {
            Err(err) => err,
            Ok(_) => panic!("deny"),
        };
        assert!(matches!(err, CoreError::Deny(CoreDeny::OwnerDenied)));
        let missing = match core.open_checked_read(GrantId::from_raw(99), "/tmp/source.txt") {
            Err(err) => err,
            Ok(_) => panic!("missing"),
        };
        assert!(matches!(missing, CoreError::UnknownGrant));
    }

    #[test]
    fn the_checked_grant_copy_keeps_a_later_edit_out_and_drop_deletes_it() {
        use crate::grant::{Approval, Core, FileRule, Manifest};
        use std::io::Write;
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"host-bytes").expect("source");
        let host = source_path.to_str().expect("utf8");
        let guest = "/granted/source.txt";
        let manifest = Manifest::new(vec![FileRule {
            path: guest.to_string(),
            read: true,
            write: false,
        }])
        .expect("manifest");
        let mut core = Core::new(manifest);
        let id = core
            .record_read(Approval::Allow, guest, host)
            .expect("record");
        let grant = core.open_checked_read(id, host).expect("open");
        let staged = stage_checked_fd(&grant, &scratch.dir(), 64).expect("stage");
        let mut writer = std::fs::OpenOptions::new()
            .append(true)
            .open(&source_path)
            .expect("append");
        writer.write_all(b"-more").expect("edit");
        assert_eq!(std::fs::read(staged.path()).expect("staged"), b"host-bytes");
        let path = staged.path().to_path_buf();
        drop(staged);
        assert!(!path.exists());
    }
}
