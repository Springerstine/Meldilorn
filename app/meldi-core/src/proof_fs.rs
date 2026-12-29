// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner-only proof files. Directories are mode 0700. Files are mode 0600.
//! Opens use `O_NOFOLLOW` and `O_NONBLOCK` through `OpenOptionsExt`.
//! That path needs no unsafe code. Writes go to a temp file, then rename.
//! This crate forbids unsafe code.
//! Directory create walks each path component with `symlink_metadata`.
//! Mode changes use `File::set_permissions` on an open fd (`fchmod`).

#[cfg(unix)]
use std::fs::OpenOptions;
use std::fs::{self, File};
#[cfg(unix)]
use std::io::Write;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::proof::ProofError;

/// One proof file may hold this many bytes. Growth past the cap fails closed.
pub const PROOF_FILE_MAX: usize = 1_048_576;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Linux `O_NOFOLLOW` for x86 and x86_64.
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "x86_64", target_arch = "x86")
))]
const O_NOFOLLOW: i32 = 0o400000;

/// Linux `O_NOFOLLOW` for arm, arm64, and powerpc.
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
        target_arch = "powerpc64",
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

/// Walk every component. A symlink anywhere on the path fails closed.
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

pub(crate) fn read_capped_string(path: &Path, cap: usize) -> Result<String, ProofError> {
    let bytes = read_capped(path, cap)?;
    String::from_utf8(bytes).map_err(|_| ProofError::NotProved)
}

pub(crate) fn write_new_or_same(path: &Path, bytes: &[u8]) -> Result<(), ProofError> {
    if bytes.len() > PROOF_FILE_MAX {
        return Err(ProofError::NotProved);
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(ProofError::NotProved),
        Ok(_) => {
            let existing = read_capped(path, PROOF_FILE_MAX)?;
            if existing == bytes {
                return Ok(());
            }
            return Err(ProofError::NotProved);
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(ProofError::NotProved),
    }
    replace_private(path, bytes)
}

pub(crate) fn append_capped(path: &Path, extra: &[u8], cap: usize) -> Result<(), ProofError> {
    let mut bytes = match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(ProofError::NotProved),
        Ok(_) => read_capped(path, cap)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return Err(ProofError::NotProved),
    };
    if bytes.len().saturating_add(extra.len()) > cap {
        return Err(ProofError::NotProved);
    }
    bytes.extend_from_slice(extra);
    replace_private(path, &bytes)
}

pub(crate) fn replace_private(path: &Path, bytes: &[u8]) -> Result<(), ProofError> {
    if bytes.len() > PROOF_FILE_MAX {
        return Err(ProofError::NotProved);
    }
    let parent = path.parent().ok_or(ProofError::NotProved)?;
    ensure_private_dir(parent)?;
    refuse_symlink(path)?;
    let temp = temp_path(parent);
    if write_new_private(&temp, bytes).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(ProofError::NotProved);
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(ProofError::NotProved);
    }
    set_file_mode(path)?;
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

/// Open with `O_NOFOLLOW`, then `fchmod` through the fd. No path chmod.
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

fn open_read(path: &Path) -> Result<File, ProofError> {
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

fn write_new_private(path: &Path, bytes: &[u8]) -> Result<(), ProofError> {
    #[cfg(not(unix))]
    {
        let _ = path;
        let _ = bytes;
        Err(ProofError::Unsupported)
    }
    #[cfg(unix)]
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(O_NOFOLLOW | O_NONBLOCK);
        let mut file = options.open(path).map_err(|_| ProofError::NotProved)?;
        file.write_all(bytes).map_err(|_| ProofError::NotProved)?;
        file.sync_all().map_err(|_| ProofError::NotProved)?;
        Ok(())
    }
}

fn temp_path(parent: &Path) -> PathBuf {
    let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".meldi-proof-{}-{n}", std::process::id()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_symlinked_parent_dir_is_refused() {
        let base = std::env::temp_dir().join(format!(
            "meldi-proof-fs-link-{}-{}",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("base");
        let real = base.join("real");
        fs::create_dir(&real).expect("real");
        let link = base.join("link");
        symlink(&real, &link).expect("symlink");
        let nested = link.join("child");
        assert_eq!(ensure_private_dir(&nested), Err(ProofError::NotProved));
        let _ = fs::remove_dir_all(&base);
    }
}
