// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Host file helpers for the memory file store.
//! The page crate cannot call these. The core keeps its own copy for profiles and staging.

#[cfg(not(unix))]
compile_error!("the memory file store fails closed off unix");

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "x86_64", target_arch = "x86")
))]
const O_NOFOLLOW: i32 = 0o400000;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
const O_NOFOLLOW: i32 = 0o100000;

#[cfg(target_os = "macos")]
const O_NOFOLLOW: i32 = 0x100;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
const O_NONBLOCK: i32 = 0o4000;

#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x4;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    not(any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64",
    ))
))]
compile_error!("O_NOFOLLOW and O_NONBLOCK are not verified for this Linux arch");

#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_os = "macos"))
))]
compile_error!("O_NONBLOCK is not verified for this unix");

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

pub(crate) fn ensure_owner_dir(path: &Path) -> io::Result<()> {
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

pub(crate) fn nofollow_flag() -> i32 {
    O_NOFOLLOW
}

pub(crate) fn nofollow_nonblock_flags() -> i32 {
    O_NOFOLLOW | O_NONBLOCK
}

pub(crate) fn try_lock_file(path: &Path) -> io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
    }
    let file = match options.open(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
        Ok(file) => file,
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => Err(err),
    }
}

pub(crate) fn open_nofollow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
    }
    options.open(path)
}

/// Open a regular file. `O_NONBLOCK` stays set.
/// A regular-file read does not block, so the flag does not need to be cleared.
/// Clearing it needs `fcntl`, and that call is unsafe. This crate forbids unsafe.
/// A FIFO or other non-regular file is refused before any read.
pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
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

pub(crate) fn tighten_file(path: &Path) -> io::Result<()> {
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
        return Err(io::Error::new(io::ErrorKind::Unsupported, "unix only"));
    }
    #[cfg(unix)]
    Ok(())
}

pub(crate) fn single_link(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() <= 1
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

pub(crate) fn fsync_dir(path: &Path) -> io::Result<()> {
    let dir = File::open(path)?;
    dir.sync_all()
}

pub(crate) fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(O_NOFOLLOW);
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
        let _ = path;
        Err(io::Error::new(io::ErrorKind::Unsupported, "unix only"))
    }
}
