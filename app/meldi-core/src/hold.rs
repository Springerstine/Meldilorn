// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Granted-path hold for two tiers.
//! Spike S3 recorded the split. See `docs/changes/spike-s3-sandbox/result.md`.
//! Podman and Docker mounted the granted path with `--read-only` and a `:ro` volume.
//! That write failed with EROFS (https://man7.org/linux/man-pages/man3/errno.3.html).
//! The Wasmtime CLI `--dir` preopen accepted the write.
//! This module records that split. It does not spawn either runtime.
//!
//! Path checks here are lexical. They do not resolve symbolic links.
//! `host_file` canonicalizes the host file and opens it before `SandboxPort`.
//! The container volume source is the checked fd, for example `/proc/self/fd/N`.
//! This module does not put the bare host path in that volume argument.

use std::fmt;
use std::fs::File;

/// Same non-root user as the S3 container argv (`65534:65534`).
const CONTAINER_USER: &str = "65534:65534";

/// Tier that receives one granted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxTier {
    /// `wasmtime run --dir`. This CLI has no read-only switch on `--dir`.
    WasmtimeCli,
    /// Podman or Docker. The granted file is a read-only mount.
    Container,
}

/// How the tier holds the granted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathHold {
    /// The plan mounts the file read-only.
    ReadOnly,
    /// The plan does not hold the file read-only.
    NotReadOnly,
}

/// Mount plan for one granted file. The tier chooses the hold.
/// `host_file` is a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_path_hold_plan() {
///     needs_debug::<meldi_core::PathHoldPlan>();
/// }
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct PathHoldPlan {
    tier: SandboxTier,
    hold: PathHold,
    host_file: String,
    guest_file: String,
    args: Vec<String>,
}

impl PathHoldPlan {
    pub fn tier(&self) -> SandboxTier {
        self.tier
    }

    pub fn hold(&self) -> PathHold {
        self.hold
    }

    pub fn holds_granted_path_read_only(&self) -> bool {
        self.hold == PathHold::ReadOnly
    }

    pub fn host_file(&self) -> &str {
        &self.host_file
    }

    pub fn guest_file(&self) -> &str {
        &self.guest_file
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }
}

/// The path is not a safe absolute path, or the checked fd does not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldError {
    BadPath,
    /// The fd path and the open file do not name the same inode.
    /// The detail does not include a host path.
    CheckedFd,
}

impl fmt::Display for HoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HoldError::BadPath => "bad granted path",
            HoldError::CheckedFd => "the checked fd does not match the granted file",
        })
    }
}

/// Build the hold for one tier. The caller cannot choose the hold.
/// `host_file` is the mount source. `guest_file` is the granted file.
pub(crate) fn plan_granted_path(
    tier: SandboxTier,
    host_file: &str,
    guest_file: &str,
) -> Result<PathHoldPlan, HoldError> {
    let host = normalize_abs(host_file)?;
    let guest = normalize_abs(guest_file)?;
    plan_normalized(tier, &host, &guest)
}

/// Lexical absolute path. `.`, `..`, empty segments, and a symlink-looking
/// segment fail. This function does not call canonicalize.
pub(crate) fn normalize_abs(path: &str) -> Result<String, HoldError> {
    if path.is_empty() || !path.starts_with('/') {
        return Err(HoldError::BadPath);
    }
    if path.chars().any(|ch| {
        ch == '\0' || ch == '\\' || ch == ':' || ch == ',' || ch.is_whitespace() || ch.is_control()
    }) || path.contains("->")
    {
        return Err(HoldError::BadPath);
    }
    let body = &path[1..];
    if body.is_empty() {
        return Err(HoldError::BadPath);
    }
    let mut parts = Vec::new();
    for part in body.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(HoldError::BadPath);
        }
        parts.push(part);
    }
    Ok(format!("/{}", parts.join("/")))
}

/// A trailing slash is the lexical form of a directory.
/// `/` itself stays a bad path. This check does not call canonicalize.
pub(crate) fn is_directory_form(path: &str) -> bool {
    path.len() > 1 && (path.ends_with('/') || path.ends_with("/."))
}

fn plan_normalized(tier: SandboxTier, host: &str, guest: &str) -> Result<PathHoldPlan, HoldError> {
    let (hold, args) = match tier {
        // The volume is bound from the open fd. This plan has no mount source.
        SandboxTier::Container => (PathHold::ReadOnly, Vec::new()),
        SandboxTier::WasmtimeCli => (
            PathHold::NotReadOnly,
            vec!["--dir".to_string(), format!("{host}::{guest}")],
        ),
    };
    Ok(PathHoldPlan {
        tier,
        hold,
        host_file: host.to_string(),
        guest_file: guest.to_string(),
        args,
    })
}

/// Bind the container volume to the open file's fd.
/// This call re-checks the fd path and the approved path, then builds the
/// volume argument. It does not pass the bare host path.
pub(crate) fn bind_checked_fd(plan: PathHoldPlan, file: &File) -> Result<PathHoldPlan, HoldError> {
    if plan.tier != SandboxTier::Container {
        return Err(HoldError::CheckedFd);
    }
    #[cfg(unix)]
    {
        bind_checked_fd_unix(plan, file)
    }
    #[cfg(not(unix))]
    {
        let _ = (plan, file);
        Err(HoldError::CheckedFd)
    }
}

/// Isolation flags from the S3 EROFS argv, plus a read-only file mount.
/// This plan does not set `seccomp=`.
/// Spike S3 copies `/usr/share/containers/seccomp.json` and denies socket calls.
/// That host base profile is not in this tree.
/// A stand-in profile would replace the runtime default.
/// `--network=none` stays. Spike S3 recorded that this flag still allowed a loopback bind.
/// This plan does not claim a loopback block.
/// This plan does not pass `--tmpfs`.
/// Podman with `--read-only` still mounts a read-write tmpfs on `/dev`,
/// `/dev/shm`, `/run`, `/tmp`, and `/var/tmp` when `--read-only-tmpfs` stays
/// at its default (true).
/// Source: https://docs.podman.io/en/latest/markdown/podman-run.1.html
/// The S3 Docker argv did not set `--read-only-tmpfs=false`, so this shared
/// plan does not set it either. Those Podman mounts are the remaining
/// writable paths. They are not the granted file.
fn container_args(checked_fd: &str, guest: &str) -> Vec<String> {
    vec![
        "--network=none".to_string(),
        "--user".to_string(),
        CONTAINER_USER.to_string(),
        "--read-only".to_string(),
        "--cap-drop=ALL".to_string(),
        "--security-opt=no-new-privileges".to_string(),
        "--pids-limit=32".to_string(),
        "--memory=128m".to_string(),
        "--volume".to_string(),
        format!("{checked_fd}:{guest}:ro"),
    ]
}

/// Linux and Android expose the open file at `/proc/self/fd/N`.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn checked_fd_source(fd: i32) -> String {
    format!("/proc/self/fd/{fd}")
}

/// macOS exposes the open file at `/dev/fd/N`.
#[cfg(target_os = "macos")]
fn checked_fd_source(fd: i32) -> String {
    format!("/dev/fd/{fd}")
}

#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_os = "macos"))
))]
compile_error!("checked fd path is not verified for this unix");

#[cfg(unix)]
fn bind_checked_fd_unix(mut plan: PathHoldPlan, file: &File) -> Result<PathHoldPlan, HoldError> {
    use std::os::unix::io::AsRawFd;
    let fd = file.as_raw_fd();
    if fd < 0 {
        return Err(HoldError::CheckedFd);
    }
    let source = checked_fd_source(fd);
    same_file(file.metadata().map_err(|_| HoldError::CheckedFd)?, &source)?;
    fd_path_matches_host(&source, &plan.host_file)?;
    let guest = plan.guest_file.clone();
    plan.args = container_args(&source, &guest);
    Ok(plan)
}

#[cfg(unix)]
fn same_file(opened: std::fs::Metadata, fd_path: &str) -> Result<(), HoldError> {
    use std::os::unix::fs::MetadataExt;
    let via_fd = std::fs::metadata(fd_path).map_err(|_| HoldError::CheckedFd)?;
    if opened.dev() == via_fd.dev() && opened.ino() == via_fd.ino() {
        Ok(())
    } else {
        Err(HoldError::CheckedFd)
    }
}

/// The fd path and the approved host path name the same file.
/// This check does not put the host path into a volume argument.
pub(crate) fn fd_path_matches_host(fd_path: &str, host: &str) -> Result<(), HoldError> {
    #[cfg(not(unix))]
    {
        let _ = (fd_path, host);
        return Err(HoldError::CheckedFd);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let via_fd = std::fs::metadata(fd_path).map_err(|_| HoldError::CheckedFd)?;
        let via_host = std::fs::metadata(host).map_err(|_| HoldError::CheckedFd)?;
        if via_fd.dev() == via_host.dev() && via_fd.ino() == via_host.ino() {
            Ok(())
        } else {
            Err(HoldError::CheckedFd)
        }
    }
}

/// True when `path` is `/proc/self/fd/N` or `/dev/fd/N`.
pub(crate) fn is_checked_fd_path(path: &str) -> bool {
    let rest = path
        .strip_prefix("/proc/self/fd/")
        .or_else(|| path.strip_prefix("/dev/fd/"));
    match rest {
        Some(digits) => !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
        None => false,
    }
}

/// Volume source from `--volume` `{source}:{guest}:ro`.
/// The source is the checked fd path. It is not the bare host path.
pub(crate) fn volume_source(args: &[String]) -> Option<&str> {
    let index = args.iter().position(|arg| arg == "--volume")?;
    let spec = args.get(index.checked_add(1)?)?;
    let body = spec.strip_suffix(":ro")?;
    let (source, _guest) = body.rsplit_once(':')?;
    if source.is_empty() {
        None
    } else {
        Some(source)
    }
}
