// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Open one granted host file after a canonicalize check.
//! The check runs before `SandboxPort`.
//! A symlink that leaves the grant, a symlink inside the grant, a symlink in
//! a parent directory, a missing file, a directory, a hard link, and a
//! non-regular file all refuse the open.
//!
//! Linux x86_64, x86, aarch64, arm, powerpc, and powerpc64 build. macOS
//! builds. Every other Linux arch and every other unix target fail at compile
//! time. On arm, arm64, and powerpc, `O_NOFOLLOW` is `0o100000`. On arm64,
//! `0o400000` is `O_LARGEFILE`. macOS sets `O_NOFOLLOW` (`0x100`) and
//! `O_NONBLOCK` (`0x4`).
//! `cfg(not(unix))` returns `HostPlatformUnsupported`. It does not open the
//! file with the unix checks compiled out.
//!
//! The open sets `O_NONBLOCK` so a FIFO open returns at once. Clearing that
//! flag needs `fcntl` `F_SETFL`. That call is unsafe. This crate forbids
//! unsafe code. `libc` is not a direct dependency. The returned file stays
//! non-blocking.

use std::fs::File;
#[cfg(unix)]
use std::fs::{self, Metadata, OpenOptions};
#[cfg(unix)]
use std::io::ErrorKind;
#[cfg(any(unix, test))]
use std::path::Path;
#[cfg(unix)]
use std::path::{Component, PathBuf};

#[cfg(unix)]
use crate::grant::CoreDeny;
use crate::grant::CoreError;

/// Linux `O_NOFOLLOW` for x86 and x86_64.
/// `include/uapi/asm-generic/fcntl.h` in Linux 6.12 sets `O_NOFOLLOW` to
/// `00400000` octal. x86_64 uses that generic header.
/// https://github.com/torvalds/linux/blob/v6.12/include/uapi/asm-generic/fcntl.h
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "x86_64", target_arch = "x86")
))]
pub(crate) const O_NOFOLLOW: i32 = 0o400000;

/// Linux `O_NOFOLLOW` for arm, arm64, and powerpc.
/// arm64 `arch/arm64/include/uapi/asm/fcntl.h` sets `O_NOFOLLOW` to `0100000`
/// octal and `O_LARGEFILE` to `0400000` octal. `0o400000` is `O_LARGEFILE`
/// on that arch. arm and powerpc use the same `O_NOFOLLOW` value.
/// https://github.com/torvalds/linux/blob/v6.12/arch/arm64/include/uapi/asm/fcntl.h
/// https://github.com/torvalds/linux/blob/v6.12/arch/arm/include/uapi/asm/fcntl.h
/// https://github.com/torvalds/linux/blob/v6.12/arch/powerpc/include/uapi/asm/fcntl.h
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
pub(crate) const O_NOFOLLOW: i32 = 0o100000;

/// Linux `O_NONBLOCK` for the arches whose `O_NOFOLLOW` is verified above.
/// Those headers do not override `O_NONBLOCK`. The generic value is `00004000`
/// octal.
/// https://github.com/torvalds/linux/blob/v6.12/include/uapi/asm-generic/fcntl.h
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
pub(crate) const O_NONBLOCK: i32 = 0o4000;

/// macOS `O_NOFOLLOW` from XNU `bsd/sys/fcntl.h` (`0x00000100`).
/// https://github.com/apple-oss-distributions/xnu/blob/xnu-11215.81.4/bsd/sys/fcntl.h
#[cfg(target_os = "macos")]
pub(crate) const O_NOFOLLOW: i32 = 0x100;

/// macOS `O_NONBLOCK` from XNU `bsd/sys/fcntl.h` (`0x00000004`).
/// https://github.com/apple-oss-distributions/xnu/blob/xnu-11215.81.4/bsd/sys/fcntl.h
#[cfg(target_os = "macos")]
pub(crate) const O_NONBLOCK: i32 = 0x4;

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

pub(crate) struct OpenedHost {
    pub file: File,
}

#[cfg(unix)]
struct Walked {
    meta: Metadata,
    symlink: Option<PathBuf>,
}

/// Open `approved` read-only when it is that exact regular file.
/// `approved` is already a normalized absolute path.
/// On `cfg(not(unix))` this returns `HostPlatformUnsupported` and does not
/// stat or open the path.
pub(crate) fn open_granted_host(approved: &str) -> Result<OpenedHost, CoreError> {
    #[cfg(not(unix))]
    {
        let _ = approved;
        Err(CoreError::HostPlatformUnsupported)
    }
    #[cfg(unix)]
    {
        open_granted_host_unix(approved)
    }
}

#[cfg(unix)]
fn open_granted_host_unix(approved: &str) -> Result<OpenedHost, CoreError> {
    let path = Path::new(approved);
    let grant_root = path.parent().ok_or(CoreError::Deny(CoreDeny::BadPath))?;
    let mut walked = walk_components(path)?;
    if let Some(link) = walked.symlink.clone() {
        if link.as_path() == path {
            return Err(symlink_error(&link, grant_root));
        }
        // Compare the canonicalize result. Do not drop it.
        // A symlink loop fails canonicalize. That error uses the I/O map.
        // This crate does not map ELOOP to its own error.
        let canonical = fs::canonicalize(path).map_err(io_error)?;
        if !canonical_matches(&canonical, path, grant_root) {
            return Err(CoreError::CanonicalPathOutside);
        }
        walked = walk_components(path)?;
        if walked.symlink.is_some() {
            return Err(CoreError::CanonicalPathOutside);
        }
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
    if !canonical_matches(&canonical, path, grant_root) {
        return Err(CoreError::CanonicalPathOutside);
    }
    #[cfg(all(test, unix))]
    run_before_open(path);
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
    use std::os::unix::fs::MetadataExt;
    if opened.ino() != meta.ino() || opened.dev() != meta.dev() {
        return Err(CoreError::HostInodeChanged);
    }
    // `O_NONBLOCK` stays set. `fcntl(F_SETFL)` is unsafe. See the module note.
    Ok(OpenedHost { file })
}

/// Each component is statted once.
#[cfg(unix)]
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

/// The canonical path stays inside the grant root and matches the walked path.
/// The compare is textual. `/a/bc` does not start with `/a/b`.
/// The root is not a granted file.
/// A case-only mismatch fails closed.
#[cfg(unix)]
pub(crate) fn canonical_matches(canonical: &Path, walked: &Path, grant_root: &Path) -> bool {
    canonical.starts_with(grant_root) && canonical != grant_root && canonical == walked
}

#[cfg(all(test, unix))]
thread_local! {
    static BEFORE_OPEN: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
}

/// Test seam. The hook runs after the walk and before the open.
#[cfg(all(test, unix))]
pub(crate) fn testing_set_before_open(hook: Option<fn(&Path)>) {
    BEFORE_OPEN.with(|slot| slot.set(hook));
}

#[cfg(all(test, unix))]
fn run_before_open(path: &Path) {
    if let Some(hook) = BEFORE_OPEN.with(|slot| slot.get()) {
        hook(path);
    }
}

#[cfg(unix)]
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

#[cfg(any(unix, test))]
pub(crate) fn open_read_only(path: &Path) -> Result<File, CoreError> {
    #[cfg(unix)]
    {
        let mut options = OpenOptions::new();
        options.read(true).write(false).create(false).append(false);
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(open_flags());
        options.open(path).map_err(io_error)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(CoreError::HostPlatformUnsupported)
    }
}

#[cfg(unix)]
fn open_flags() -> i32 {
    O_NONBLOCK | O_NOFOLLOW
}

/// `NotFound` is `HostFileMissing`.
/// Every other I/O error is `HostFileUnreadable`.
/// A symlink loop is one of those errors. This function does not map ELOOP.
#[cfg(unix)]
fn io_error(err: std::io::Error) -> CoreError {
    if err.kind() == ErrorKind::NotFound {
        CoreError::HostFileMissing
    } else {
        CoreError::HostFileUnreadable
    }
}
