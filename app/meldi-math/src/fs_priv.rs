// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only files for the math module store.
//! Directories are mode 0700. Files are mode 0600.
//! Opens use `O_NOFOLLOW` and `O_NONBLOCK` through `OpenOptionsExt`.
//! That path needs no unsafe code. This crate forbids unsafe code.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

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
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                let mut builder = fs::DirBuilder::new();
                builder.recursive(true);
                builder.mode(0o700);
                builder.create(path).map_err(|_| ProofError::NotProved)?;
            }
            #[cfg(not(unix))]
            {
                let _ = path;
                return Err(ProofError::NotProved);
            }
        }
        Ok(meta) if meta.file_type().is_symlink() => return Err(ProofError::NotProved),
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(ProofError::NotProved),
        Err(_) => return Err(ProofError::NotProved),
    }
    set_mode(path, 0o700)
}

pub(crate) fn refuse_symlink(path: &Path) -> Result<(), ProofError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ProofError::NotProved),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(ProofError::NotProved),
    }
}

pub(crate) fn set_file_mode(path: &Path) -> Result<(), ProofError> {
    set_mode(path, 0o600)
}

pub(crate) fn open_nofollow(path: &Path) -> Result<(), ProofError> {
    refuse_symlink(path)?;
    if !path.exists() {
        return Ok(());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
    }
    let file = options.open(path).map_err(|_| ProofError::NotProved)?;
    let meta = file.metadata().map_err(|_| ProofError::NotProved)?;
    if !meta.is_file() {
        return Err(ProofError::NotProved);
    }
    Ok(())
}

fn set_mode(path: &Path, mode: u32) -> Result<(), ProofError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|_| ProofError::NotProved)?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        let _ = mode;
        Err(ProofError::NotProved)
    }
}
