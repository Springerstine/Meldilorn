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

use std::fmt;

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
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// The path is not a safe absolute path for this slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldError {
    BadPath,
}

impl fmt::Display for HoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bad granted path")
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
        SandboxTier::Container => (PathHold::ReadOnly, container_args(host, guest)),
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
fn container_args(host: &str, guest: &str) -> Vec<String> {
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
        format!("{host}:{guest}:ro"),
    ]
}
