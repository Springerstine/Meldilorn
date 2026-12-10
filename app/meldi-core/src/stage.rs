// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Private staging copy. The core reads a checked source fd.
//! It writes those bytes to a new file. The caller passes the size limit.
//! This module emits no mount.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageError {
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
        let _ = fs::remove_file(&self.path);
    }
}

/// Delete stale regular files in the staging directory.
/// A symlink, a directory, or a file with more than one link is an error.
/// This function deletes nothing in that case.
pub fn sweep_staged_files(dir: &Path) -> Result<(), StageError> {
    match fs::symlink_metadata(dir) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(StageError::Failed),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err(StageError::Failed);
        }
        Ok(_) => {}
    }
    let entries = fs::read_dir(dir).map_err(|_| StageError::Failed)?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| StageError::Failed)?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| StageError::Failed)?;
        if meta.file_type().is_symlink() || !meta.is_file() || !crate::owner_fs::single_link(&meta)
        {
            return Err(StageError::Failed);
        }
        files.push(path);
    }
    for path in files {
        fs::remove_file(path).map_err(|_| StageError::Failed)?;
    }
    crate::owner_fs::tighten_dir(dir).map_err(|_| StageError::Failed)?;
    crate::owner_fs::fsync_dir(dir).map_err(|_| StageError::Failed)
}

/// Copy bytes from `source` into a new owner-only file.
/// `max_bytes` is the caller limit. This function does not pick a product limit.
/// A failed check deletes the new file and returns an error.
pub fn stage_checked_fd(
    source: &File,
    dir: &Path,
    max_bytes: u64,
) -> Result<StagedCopy, StageError> {
    sweep_staged_files(dir)?;
    crate::owner_fs::ensure_owner_dir(dir).map_err(|_| StageError::Failed)?;
    let mut source = source.try_clone().map_err(|_| StageError::Failed)?;
    let meta = source.metadata().map_err(|_| StageError::Failed)?;
    if !meta.is_file() {
        return Err(StageError::Failed);
    }
    if meta.len() > max_bytes {
        return Err(StageError::TooLarge);
    }
    let path = dir.join(staged_name()?);
    let mut created = CreatedFile {
        path: path.clone(),
        armed: true,
    };
    {
        let mut file = open_private(&path)?;
        copy_from_start(&mut source, &mut file, max_bytes)?;
        file.sync_all().map_err(|_| StageError::Failed)?;
    }
    check_staged_file(&path)?;
    crate::owner_fs::fsync_dir(dir).map_err(|_| StageError::Failed)?;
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
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn open_private(path: &Path) -> Result<File, StageError> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|_| StageError::Failed)
}

fn copy_from_start(source: &mut File, dest: &mut File, max_bytes: u64) -> Result<(), StageError> {
    let start = source.stream_position().map_err(|_| StageError::Failed)?;
    let seek = source.seek(SeekFrom::Start(0));
    let copied = seek.and_then(|_| copy_limited(source, dest, max_bytes));
    let _ = source.seek(SeekFrom::Start(start));
    copied.map_err(|err| match err.kind() {
        io::ErrorKind::FileTooLarge => StageError::TooLarge,
        _ => StageError::Failed,
    })
}

fn copy_limited(source: &mut File, dest: &mut File, max_bytes: u64) -> io::Result<()> {
    let mut buf = [0u8; 8192];
    let mut total = 0u64;
    loop {
        let read = source.read(&mut buf)?;
        if read == 0 {
            return Ok(());
        }
        let read = read as u64;
        let next = total
            .checked_add(read)
            .ok_or_else(|| io::Error::new(io::ErrorKind::FileTooLarge, "size"))?;
        if next > max_bytes {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "size"));
        }
        total = next;
        dest.write_all(&buf[..read as usize])?;
    }
}

fn check_staged_file(path: &Path) -> Result<(), StageError> {
    let meta = fs::symlink_metadata(path).map_err(|_| StageError::Failed)?;
    if meta.file_type().is_symlink() || !meta.is_file() || !crate::owner_fs::single_link(&meta) {
        return Err(StageError::Failed);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o777 != 0o600 {
            return Err(StageError::Failed);
        }
    }
    Ok(())
}

fn staged_name() -> Result<String, StageError> {
    let mut bytes = [0u8; 16];
    let mut random = File::open("/dev/urandom").map_err(|_| StageError::Failed)?;
    random
        .read_exact(&mut bytes)
        .map_err(|_| StageError::Failed)?;
    let mut name = String::from("staged-");
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in bytes {
        name.push(HEX[(byte >> 4) as usize] as char);
        name.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{stage_checked_fd, sweep_staged_files, StageError};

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
        let source = std::fs::File::open(&source_path).expect("open");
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
        let source = std::fs::File::open(&source_path).expect("open");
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
        let source = std::fs::File::open(&source_path).expect("open");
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
        let stale = dir.join("staged-stale");
        std::fs::write(&stale, b"left").expect("stale");
        sweep_staged_files(&dir).expect("sweep");
        assert!(!stale.exists());
        #[cfg(unix)]
        assert_eq!(perm_bits(&dir), 0o700);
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
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = std::fs::File::open(&source_path).expect("open");
        let err = match stage_checked_fd(&source, &dir, 64) {
            Err(err) => err,
            Ok(_) => panic!("symlink"),
        };
        assert_eq!(err, StageError::Failed);
        assert_eq!(std::fs::read(&outside).expect("untouched"), b"secret");
        assert!(dir.join("staged-link").symlink_metadata().is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn hard_linked_staged_file_fails_the_next_sweep() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = std::fs::File::open(&source_path).expect("open");
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        std::fs::hard_link(staged.path(), scratch.dir().join("extra")).expect("link");
        let err = sweep_staged_files(&scratch.dir()).expect_err("nlink");
        assert_eq!(err, StageError::Failed);
        assert!(staged.path().is_file());
    }

    #[test]
    fn a_directory_fd_fails_and_writes_no_file() {
        let scratch = Scratch::new();
        let source = std::fs::File::open(&scratch.root).expect("dir fd");
        let err = match stage_checked_fd(&source, &scratch.dir(), 64) {
            Err(err) => err,
            Ok(_) => panic!("dir"),
        };
        assert_eq!(err, StageError::Failed);
        assert!(!scratch.dir().join("staged-missing").exists());
        let entries = std::fs::read_dir(scratch.dir()).expect("dir");
        assert_eq!(entries.count(), 0);
    }

    #[test]
    fn the_copy_starts_at_the_beginning_of_the_fd() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"abcdef").expect("source");
        let mut source = std::fs::File::open(&source_path).expect("open");
        source.seek(SeekFrom::Start(3)).expect("seek");
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        assert_eq!(std::fs::read(staged.path()).expect("staged"), b"abcdef");
        assert_eq!(source.stream_position().expect("pos"), 3);
    }

    #[test]
    fn a_staged_copy_does_not_emit_a_mount() {
        let scratch = Scratch::new();
        let source_path = scratch.root.join("source.txt");
        std::fs::write(&source_path, b"ok").expect("source");
        let source = std::fs::File::open(&source_path).expect("open");
        let staged = stage_checked_fd(&source, &scratch.dir(), 64).expect("stage");
        let plan = crate::hold::plan_granted_path(
            crate::hold::SandboxTier::Container,
            "/var/grant/ok.txt",
            "/granted/ok.txt",
        )
        .expect("plan");
        let err = match crate::hold::bind_checked_fd(plan, &source) {
            Err(err) => err,
            Ok(_) => panic!("bind"),
        };
        assert_eq!(err, crate::hold::HoldError::NoHandoff);
        assert!(staged.path().is_file());
        let again = crate::hold::plan_granted_path(
            crate::hold::SandboxTier::Container,
            "/var/grant/ok.txt",
            "/granted/ok.txt",
        )
        .expect("plan");
        assert!(again.args().is_empty());
    }
}
