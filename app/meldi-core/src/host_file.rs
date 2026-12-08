// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Open one granted host file after a canonicalize check.
//! The check runs before `SandboxPort`.
//! A symlink that leaves the grant, a canonical path that is not the granted
//! file, a missing file, and a directory all refuse the open.

use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Component, Path};

use crate::grant::{CoreDeny, CoreError};

/// Linux `O_NOFOLLOW` from glibc `bits/fcntl-linux.h` (`0400000` octal).
/// The flag refuses a symlink at the final component.
#[cfg(target_os = "linux")]
const O_NOFOLLOW: i32 = 0o400000;

pub(crate) struct OpenedHost {
    pub file: File,
}

/// Open `approved` read-only when it is that exact regular file.
/// `approved` is already a normalized absolute path.
pub(crate) fn open_granted_host(approved: &str) -> Result<OpenedHost, CoreError> {
    let path = Path::new(approved);
    let grant_root = path.parent().ok_or(CoreError::Deny(CoreDeny::BadPath))?;
    let meta = fs::symlink_metadata(path).map_err(io_error)?;
    if let Some(link) = first_symlink(path)? {
        return Err(symlink_error(&link, grant_root));
    }
    if meta.file_type().is_dir() {
        return Err(CoreError::HostIsDirectory);
    }
    if !meta.file_type().is_file() {
        return Err(CoreError::HostNotAFile);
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.ino() != meta.ino() || opened.dev() != meta.dev() {
            return Err(CoreError::CanonicalPathOutside);
        }
    }
    Ok(OpenedHost { file })
}

fn first_symlink(path: &Path) -> Result<Option<std::path::PathBuf>, CoreError> {
    let mut acc = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => acc.push(component.as_os_str()),
            Component::Normal(part) => {
                acc.push(part);
                let meta = fs::symlink_metadata(&acc).map_err(io_error)?;
                if meta.file_type().is_symlink() {
                    return Ok(Some(acc));
                }
            }
            Component::CurDir | Component::ParentDir | Component::Prefix(_) => {
                return Err(CoreError::Deny(CoreDeny::BadPath));
            }
        }
    }
    Ok(None)
}

fn symlink_error(link: &Path, grant_root: &Path) -> CoreError {
    match fs::canonicalize(link) {
        Ok(target) if target.starts_with(grant_root) => CoreError::CanonicalPathOutside,
        Ok(_) => CoreError::SymlinkLeavesGrant,
        Err(err) => io_error(err),
    }
}

fn open_read_only(path: &Path) -> Result<File, CoreError> {
    let mut options = OpenOptions::new();
    options.read(true).write(false).create(false).append(false);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW);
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
