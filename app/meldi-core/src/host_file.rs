// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Open one granted host file after a canonicalize check.
//! The check runs before `SandboxPort`.
//! A symlink that leaves the grant, a symlink inside the grant, a missing
//! file, a directory, a hard link, and a non-regular file all refuse the open.
//!
//! Linux sets `O_NOFOLLOW` and `O_NONBLOCK`, then compares dev and inode.
//! macOS compares dev and inode and does not set `O_NOFOLLOW`.
//! Windows is not supported here and is not verified.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::grant::{CoreDeny, CoreError};

/// Linux `O_NOFOLLOW` from glibc `bits/fcntl-linux.h` (`0400000` octal).
#[cfg(target_os = "linux")]
const O_NOFOLLOW: i32 = 0o400000;

/// Linux `O_NONBLOCK` from glibc `bits/fcntl-linux.h` (`04000` octal).
/// A FIFO open for read returns at once when no writer is waiting.
#[cfg(target_os = "linux")]
const O_NONBLOCK: i32 = 0o4000;

pub(crate) struct OpenedHost {
    pub file: File,
}

struct Walked {
    meta: Metadata,
    symlink: Option<PathBuf>,
}

/// Open `approved` read-only when it is that exact regular file.
/// `approved` is already a normalized absolute path.
pub(crate) fn open_granted_host(approved: &str) -> Result<OpenedHost, CoreError> {
    let path = Path::new(approved);
    let grant_root = path.parent().ok_or(CoreError::Deny(CoreDeny::BadPath))?;
    let walked = walk_components(path)?;
    if let Some(link) = walked.symlink {
        return Err(symlink_error(&link, grant_root));
    }
    let meta = walked.meta;
    if meta.file_type().is_dir() {
        return Err(CoreError::HostIsDirectory);
    }
    if !meta.file_type().is_file() {
        return Err(CoreError::HostNotAFile);
    }
    if extra_link(&meta) {
        return Err(CoreError::HostHasHardLink);
    }
    let canonical = fs::canonicalize(path).map_err(io_error)?;
    if canonical.as_path() != path {
        return Err(CoreError::CanonicalPathOutside);
    }
    let file = open_read_only(path)?;
    let opened = file.metadata().map_err(io_error)?;
    if opened.is_dir() {
        return Err(CoreError::HostIsDirectory);
    }
    if !opened.is_file() {
        return Err(CoreError::HostNotAFile);
    }
    if extra_link(&opened) {
        return Err(CoreError::HostHasHardLink);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.ino() != meta.ino() || opened.dev() != meta.dev() {
            return Err(CoreError::CanonicalPathOutside);
        }
    }
    Ok(OpenedHost { file })
}

/// Each component is statted once.
fn walk_components(path: &Path) -> Result<Walked, CoreError> {
    let mut acc = PathBuf::new();
    let mut last = None;
    for component in path.components() {
        match component {
            Component::RootDir => acc.push(component.as_os_str()),
            Component::Normal(part) => {
                acc.push(part);
                let meta = fs::symlink_metadata(&acc).map_err(io_error)?;
                if meta.file_type().is_symlink() {
                    return Ok(Walked {
                        meta,
                        symlink: Some(acc),
                    });
                }
                last = Some(meta);
            }
            Component::CurDir | Component::ParentDir | Component::Prefix(_) => {
                return Err(CoreError::Deny(CoreDeny::BadPath));
            }
        }
    }
    let meta = last.ok_or(CoreError::Deny(CoreDeny::BadPath))?;
    Ok(Walked {
        meta,
        symlink: None,
    })
}

fn symlink_error(link: &Path, grant_root: &Path) -> CoreError {
    match fs::canonicalize(link) {
        Ok(target) if target.starts_with(grant_root) => CoreError::SymlinkInsideGrant,
        Ok(_) => CoreError::SymlinkLeavesGrant,
        Err(err) => io_error(err),
    }
}

#[cfg(unix)]
fn extra_link(meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    meta.nlink() > 1
}

#[cfg(not(unix))]
fn extra_link(_meta: &Metadata) -> bool {
    false
}

pub(crate) fn open_read_only(path: &Path) -> Result<File, CoreError> {
    let mut options = OpenOptions::new();
    options.read(true).write(false).create(false).append(false);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
    }
    options.open(path).map_err(io_error)
}

fn io_error(err: std::io::Error) -> CoreError {
    if err.kind() == ErrorKind::NotFound {
        CoreError::HostFileMissing
    } else {
        CoreError::HostFileUnreadable
    }
}
