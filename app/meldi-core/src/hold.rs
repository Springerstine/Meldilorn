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
//! Container binding fails closed. This module does not emit a mount.
//! Runtime argv for a container stays in the adapter. No handoff exists yet.

use std::fmt;
use std::fs::File;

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
///
/// The plan does not implement `Clone`. A clone must not outlive an fd.
///
/// ```compile_fail
/// fn needs_clone<T: Clone>() {}
/// fn check_plan_not_clone() {
///     needs_clone::<meldi_core::PathHoldPlan>();
/// }
/// ```
#[derive(PartialEq, Eq)]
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

/// The path is not a safe absolute path, or no checked-fd handoff exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldError {
    BadPath,
    /// No proven handoff exists. The core emits no mount.
    /// The text does not include a host path or an fd number.
    NoHandoff,
}

impl fmt::Display for HoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            HoldError::BadPath => "bad granted path",
            HoldError::NoHandoff => "no checked-fd handoff exists. The core emits no mount",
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
        // No mount and no runtime argv. The adapter owns argv and fails closed.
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

/// A read-only bind of a staged file. The host path is a normal path.
/// This function does not open the file. The caller checks the file first.
pub(crate) fn plan_staged_mount(
    host_file: &str,
    guest_file: &str,
) -> Result<PathHoldPlan, HoldError> {
    let host = normalize_abs(host_file)?;
    let guest = normalize_abs(guest_file)?;
    if is_directory_form(&host) || is_directory_form(&guest) {
        return Err(HoldError::BadPath);
    }
    Ok(PathHoldPlan {
        tier: SandboxTier::Container,
        hold: PathHold::ReadOnly,
        host_file: host.clone(),
        guest_file: guest.clone(),
        args: vec![
            "--mount".to_string(),
            format!("type=bind,source={host},destination={guest},readonly"),
        ],
    })
}

/// Refuse a container mount of a raw source fd on every platform.
/// macOS fails in its own branch. Linux fails in its own branch.
/// This function does not read an fd number and does not build runtime argv.
pub(crate) fn bind_checked_fd(plan: PathHoldPlan, file: &File) -> Result<PathHoldPlan, HoldError> {
    let _ = file;
    if plan.tier != SandboxTier::Container {
        return Err(HoldError::NoHandoff);
    }
    #[cfg(target_os = "macos")]
    {
        macos_bind_fails_closed()
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        linux_bind_fails_closed()
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
    {
        Err(HoldError::NoHandoff)
    }
}

/// macOS has no checked-fd handoff. Binding fails closed.
#[cfg(target_os = "macos")]
fn macos_bind_fails_closed() -> Result<PathHoldPlan, HoldError> {
    Err(HoldError::NoHandoff)
}

/// Linux and Android have no checked-fd handoff. Binding fails closed.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn linux_bind_fails_closed() -> Result<PathHoldPlan, HoldError> {
    Err(HoldError::NoHandoff)
}
