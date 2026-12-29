// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only files for the math module store.
//! Directories are mode 0700. Files are mode 0600.
//! Opens use `O_NOFOLLOW` and `O_NONBLOCK` through `OpenOptionsExt`.
//! That path needs no unsafe code. This crate forbids unsafe code.
//! Directory create walks each path component with `symlink_metadata`.
//! Mode changes use `File::set_permissions` on an open fd (`fchmod`).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use meldi_core::ProofError;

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

pub(crate) fn ensure_private_dir(path: &Path) -> Result<(), ProofError> {
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(ProofError::Unsupported)
    }
    #[cfg(unix)]
    {
        walk_no_symlink_dirs(path)?;
        fchmod_path(path, 0o700, true)
    }
}

#[cfg(unix)]
fn walk_no_symlink_dirs(path: &Path) -> Result<(), ProofError> {
    use std::os::unix::fs::DirBuilderExt;

    if path.as_os_str().is_empty() {
        return Err(ProofError::NotProved);
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(ProofError::NotProved),
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(ProofError::NotProved),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder
                    .create(&current)
                    .map_err(|_| ProofError::NotProved)?;
                match fs::symlink_metadata(&current) {
                    Ok(meta) if meta.file_type().is_symlink() => return Err(ProofError::NotProved),
                    Ok(meta) if meta.is_dir() => {}
                    _ => return Err(ProofError::NotProved),
                }
            }
            Err(_) => return Err(ProofError::NotProved),
        }
    }
    Ok(())
}

pub(crate) fn refuse_symlink(path: &Path) -> Result<(), ProofError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ProofError::NotProved),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(ProofError::NotProved),
    }
}

pub(crate) fn path_present(path: &Path) -> Result<bool, ProofError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ProofError::NotProved),
        Ok(_) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProofError::NotProved),
    }
}

pub(crate) fn set_file_mode(path: &Path) -> Result<(), ProofError> {
    #[cfg(unix)]
    {
        fchmod_path(path, 0o600, false)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(ProofError::Unsupported)
    }
}

pub(crate) fn open_nofollow(path: &Path) -> Result<(), ProofError> {
    refuse_symlink(path)?;
    if !path_present(path)? {
        return Ok(());
    }
    let file = open_read(path)?;
    let meta = file.metadata().map_err(|_| ProofError::NotProved)?;
    if !meta.is_file() {
        return Err(ProofError::NotProved);
    }
    Ok(())
}

pub(crate) fn open_read(path: &Path) -> Result<File, ProofError> {
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(ProofError::Unsupported)
    }
    #[cfg(unix)]
    {
        refuse_symlink(path)?;
        let mut options = OpenOptions::new();
        options.read(true);
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
        let file = options.open(path).map_err(|_| ProofError::NotProved)?;
        let meta = file.metadata().map_err(|_| ProofError::NotProved)?;
        if !meta.is_file() {
            return Err(ProofError::NotProved);
        }
        Ok(file)
    }
}

pub(crate) fn read_capped(path: &Path, cap: usize) -> Result<Vec<u8>, ProofError> {
    let mut file = open_read(path)?;
    let mut buf = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let n = file.read(&mut chunk).map_err(|_| ProofError::NotProved)?;
        if n == 0 {
            break;
        }
        if buf.len().saturating_add(n) > cap {
            return Err(ProofError::NotProved);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(buf)
}

pub(crate) fn precreate_private(path: &Path) -> Result<(), ProofError> {
    refuse_symlink(path)?;
    if path_present(path)? {
        return open_nofollow(path);
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(ProofError::Unsupported)
    }
    #[cfg(unix)]
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
        let file = options.open(path).map_err(|_| ProofError::NotProved)?;
        file.sync_all().map_err(|_| ProofError::NotProved)?;
        Ok(())
    }
}

#[cfg(unix)]
fn fchmod_path(path: &Path, mode: u32, expect_dir: bool) -> Result<(), ProofError> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    refuse_symlink(path)?;
    let mut options = OpenOptions::new();
    options.read(true);
    options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
    let file = options.open(path).map_err(|_| ProofError::NotProved)?;
    let meta = file.metadata().map_err(|_| ProofError::NotProved)?;
    if expect_dir {
        if !meta.is_dir() {
            return Err(ProofError::NotProved);
        }
    } else if !meta.is_file() {
        return Err(ProofError::NotProved);
    }
    file.set_permissions(fs::Permissions::from_mode(mode))
        .map_err(|_| ProofError::NotProved)?;
    Ok(())
}
