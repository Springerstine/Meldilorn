// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Granted-path hold for two tiers.
//! Spike S3 recorded the split. See `docs/changes/spike-s3-sandbox/result.md`.
//! Podman and Docker mounted the granted path with `--read-only` and a `:ro` volume.
//! That write failed with EROFS (https://man7.org/linux/man-pages/man3/errno.3.html).
//! The Wasmtime CLI `--dir` preopen accepted the write.
//! This module records that split. It does not spawn either runtime.

use std::fmt;

/// Tier that receives one granted path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxTier {
    /// `wasmtime run --dir`. This CLI has no read-only switch on `--dir`.
    WasmtimeCli,
    /// Podman or Docker. The granted path is a read-only volume.
    Container,
}

/// How the tier holds the granted path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathHold {
    /// The plan mounts the path read-only.
    ReadOnly,
    /// The plan does not hold the path read-only.
    NotReadOnly,
}

/// Host directory and guest directory for one granted path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantedPath {
    pub host_dir: String,
    pub guest_dir: String,
}

/// Mount plan for one granted path. The tier chooses the hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathHoldPlan {
    tier: SandboxTier,
    hold: PathHold,
    host_dir: String,
    guest_dir: String,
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

    pub fn host_dir(&self) -> &str {
        &self.host_dir
    }

    pub fn guest_dir(&self) -> &str {
        &self.guest_dir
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
pub fn plan_granted_path(tier: SandboxTier, path: &GrantedPath) -> Result<PathHoldPlan, HoldError> {
    let host = normalize_abs(&path.host_dir)?;
    let guest = normalize_abs(&path.guest_dir)?;
    plan_normalized(tier, &host, &guest)
}

pub(crate) fn normalize_abs(path: &str) -> Result<String, HoldError> {
    if path.is_empty()
        || !path.starts_with('/')
        || path.chars().any(|ch| {
            ch == '\0' || ch == '\\' || ch == ':' || ch.is_whitespace() || ch.is_control()
        })
    {
        return Err(HoldError::BadPath);
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(HoldError::BadPath);
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return Err(HoldError::BadPath);
    }
    Ok(format!("/{}", parts.join("/")))
}

fn plan_normalized(tier: SandboxTier, host: &str, guest: &str) -> Result<PathHoldPlan, HoldError> {
    let (hold, args) = match tier {
        SandboxTier::Container => (
            PathHold::ReadOnly,
            vec![
                "--read-only".to_string(),
                "--volume".to_string(),
                format!("{host}:{guest}:ro"),
            ],
        ),
        SandboxTier::WasmtimeCli => (
            PathHold::NotReadOnly,
            vec!["--dir".to_string(), format!("{host}::{guest}")],
        ),
    };
    Ok(PathHoldPlan {
        tier,
        hold,
        host_dir: host.to_string(),
        guest_dir: guest.to_string(),
        args,
    })
}
