// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only directories and files.
//! Each path component is checked with lstat before the next one is created.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

pub fn ensure_owner_dir(path: &Path) -> io::Result<()> {
    let mut acc = PathBuf::new();
    let parts: Vec<Component> = path.components().collect();
    for (index, component) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        match component {
            Component::Prefix(prefix) => {
                acc.push(prefix.as_os_str());
            }
            Component::RootDir => acc.push(component.as_os_str()),
            Component::CurDir => {
                if acc.as_os_str().is_empty() {
                    acc.push(".");
                }
            }
            Component::ParentDir => {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad dir"));
            }
            Component::Normal(part) => {
                acc.push(part);
                match fs::symlink_metadata(&acc) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"));
                    }
                    Ok(meta) if meta.is_dir() => {
                        if last {
                            tighten_dir(&acc)?;
                        }
                    }
                    Ok(_) => {
                        return Err(io::Error::new(
                            io::ErrorKind::AlreadyExists,
                            "not a directory",
                        ));
                    }
                    Err(err) if err.kind() == io::ErrorKind::NotFound => create_one_dir(&acc)?,
                    Err(err) => return Err(err),
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn open_nofollow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(crate::host_file::O_NOFOLLOW | crate::host_file::O_NONBLOCK);
    }
    options.open(path)
}

/// Open a regular file. `O_NONBLOCK` stays set.
/// A regular-file read does not block, so the flag does not need to be cleared.
/// Clearing it needs `fcntl`, and that call is unsafe. This crate forbids unsafe.
/// A FIFO or other non-regular file is refused before any read.
pub fn open_regular(path: &Path) -> io::Result<File> {
    let file = open_nofollow(path)?;
    let meta = file.metadata()?;
    if meta.file_type().is_symlink() || !meta.is_file() || !single_link(&meta) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad file"));
    }
    Ok(file)
}

pub(crate) fn tighten_dir(path: &Path) -> io::Result<()> {
    let file = open_nofollow(path)?;
    let meta = file.metadata()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad dir"));
    }
    tighten_fd(&file, 0o700)
}

pub fn tighten_file(path: &Path) -> io::Result<()> {
    let file = open_regular(path)?;
    tighten_fd(&file, 0o600)
}

fn tighten_fd(file: &File, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = file.metadata()?.permissions();
        perms.set_mode(mode);
        file.set_permissions(perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = (file, mode);
    }
    Ok(())
}

pub fn single_link(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() <= 1
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        true
    }
}

pub(crate) fn fsync_dir(path: &Path) -> io::Result<()> {
    let dir = File::open(path)?;
    dir.sync_all()
}

pub fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(crate::host_file::O_NOFOLLOW);
    }
    options.open(path)
}

pub(crate) fn write_private_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let tmp = dir.join(format!(".{name}.tmp"));
    match fs::symlink_metadata(&tmp) {
        Ok(meta) if meta.is_file() && single_link(&meta) => fs::remove_file(&tmp)?,
        Ok(_) => return Err(io::Error::new(io::ErrorKind::AlreadyExists, "bad temp")),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    {
        let mut file = create_private_file(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, dir.join(name))?;
    Ok(())
}

fn create_one_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder.create(path)
    }
    #[cfg(not(unix))]
    {
        fs::DirBuilder::new().create(path)
    }
}
