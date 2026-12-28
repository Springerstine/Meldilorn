// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only files. The parent directory is mode 0700. The file is mode 0600.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::host_fs::{self, nofollow_flag, nofollow_nonblock_flags};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn ensure_private_dir(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder.create(path)?;
            }
            #[cfg(not(unix))]
            {
                return Err(io::Error::new(io::ErrorKind::Unsupported, "unix only"));
            }
        }
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"));
        }
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a directory",
            ))
        }
        Err(err) => return Err(err),
    }
    check_dir(path)
}

pub(crate) fn create_private_file(path: &Path) -> io::Result<File> {
    let file = host_fs::create_private_file(path)?;
    check_file(&file)?;
    Ok(file)
}

pub(crate) fn open_private_append(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // `O_NONBLOCK` returns before `fstat` when the path is a FIFO.
        options.custom_flags(nofollow_nonblock_flags());
    }
    let file = options.open(path)?;
    check_file(&file)?;
    Ok(file)
}

pub(crate) fn open_private_read(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // `O_NONBLOCK` returns before `fstat` when the path is a FIFO.
        options.custom_flags(nofollow_nonblock_flags());
    }
    let file = options.open(path)?;
    check_file(&file)?;
    Ok(file)
}

pub(crate) fn write_new_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = create_private_file(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

/// Replace an existing private file. A missing file is created.
/// The write goes to a 0600 temp file in the 0700 parent, then an atomic rename.
pub(crate) fn replace_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
    check_dir(parent)?;
    verify_existing_target(path)?;
    let temp = temp_path(parent);
    let write_result = write_new_private(&temp, bytes);
    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    sync_dir(parent)
}

fn verify_existing_target(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"))
        }
        Ok(_) => {
            let mut options = OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                // `O_NONBLOCK` returns before `fstat` when the path is a FIFO.
                options.custom_flags(nofollow_nonblock_flags());
            }
            let file = options.open(path)?;
            check_file(&file)
        }
    }
}

fn temp_path(parent: &Path) -> PathBuf {
    let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".meldi-replace-{}-{n}", std::process::id()))
}

fn sync_dir(path: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nofollow_flag());
    }
    let dir = options.open(path)?;
    dir.sync_all()
}

fn check_dir(path: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nofollow_flag());
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad dir"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if meta.permissions().mode() & 0o777 != 0o700 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "dir mode"));
        }
        let euid = linux_euid()?;
        if meta.uid() != euid {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "dir owner"));
        }
    }
    #[cfg(not(unix))]
    {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "unix only"));
    }
    Ok(())
}

fn check_file(file: &File) -> io::Result<()> {
    let meta = file.metadata()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if meta.nlink() != 1 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "link"));
        }
        if meta.permissions().mode() & 0o777 != 0o600 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "file mode"));
        }
        let euid = linux_euid()?;
        if meta.uid() != euid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "file owner",
            ));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        Err(io::Error::new(io::ErrorKind::Unsupported, "unix only"))
    }
}

fn linux_euid() -> io::Result<u32> {
    let text = fs::read_to_string("/proc/self/status")?;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let _real = parts.next();
        let Some(euid) = parts.next() else {
            break;
        };
        return euid
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "uid"));
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "uid"))
}

#[cfg(test)]
mod tests {
    use super::{replace_private, write_new_private};
    use std::fs;
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch() -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-private-{nanos}-{n}"));
        fs::create_dir_all(&root).expect("root");
        let mut perms = fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path).expect("meta").permissions().mode() & 0o777
    }

    #[test]
    fn replace_writes_a_new_private_file() {
        let root = scratch();
        let path = root.join("note.txt");
        replace_private(&path, b"one").expect("create");
        assert_eq!(fs::read(&path).expect("read"), b"one");
        assert_eq!(mode_of(&path), 0o600);
        replace_private(&path, b"two").expect("replace");
        assert_eq!(fs::read(&path).expect("read"), b"two");
        assert_eq!(mode_of(&path), 0o600);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_refuses_a_symlink_and_leaves_the_target() {
        let root = scratch();
        let real = root.join("real.txt");
        write_new_private(&real, b"keep").expect("real");
        let link = root.join("link.txt");
        std::os::unix::fs::symlink(&real, &link).expect("link");
        let err = replace_private(&link, b"clobber").expect_err("symlink");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(&real).expect("read"), b"keep");
        assert!(fs::symlink_metadata(&link)
            .expect("meta")
            .file_type()
            .is_symlink());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_refuses_a_fifo_without_blocking() {
        let root = scratch();
        let fifo = root.join("pipe");
        let status = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        assert!(status.success());
        let started = std::time::Instant::now();
        let err = replace_private(&fifo, b"clobber").expect_err("fifo");
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(fs::symlink_metadata(&fifo)
            .expect("meta")
            .file_type()
            .is_fifo());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_refuses_a_hardlink_and_a_wrong_mode() {
        let root = scratch();
        let path = root.join("note.txt");
        write_new_private(&path, b"keep").expect("write");
        let other = root.join("other.txt");
        fs::hard_link(&path, &other).expect("hard");
        let err = replace_private(&path, b"clobber").expect_err("hardlink");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(&path).expect("read"), b"keep");
        fs::remove_file(&other).expect("unlink");
        let mut perms = fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&path, perms).expect("mode");
        let err = replace_private(&path, b"clobber").expect_err("mode");
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(&path).expect("read"), b"keep");
        let _ = fs::remove_dir_all(&root);
    }
}
