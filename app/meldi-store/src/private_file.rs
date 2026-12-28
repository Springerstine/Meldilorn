// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only files. The parent directory is mode 0700. The file is mode 0600.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::host_fs::{self, nofollow_flag, nofollow_nonblock_flags};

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
pub(crate) fn replace_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if !path.exists() {
        return write_new_private(path, bytes);
    }
    let mut options = OpenOptions::new();
    options.write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nofollow_flag());
    }
    let mut file = options.open(path)?;
    check_file(&file)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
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
