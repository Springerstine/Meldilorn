// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core permission check. `SandboxPort` runs only after this check passes.

use crate::hold::{self, GrantedPath, HoldError, PathHoldPlan, SandboxTier};
use crate::port::SandboxPort;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRule {
    pub path: String,
    pub read: bool,
    pub write: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    files: Vec<FileRule>,
}

impl Manifest {
    pub fn new(files: Vec<FileRule>) -> Result<Self, CoreDeny> {
        let mut stored = Vec::with_capacity(files.len());
        for file in files {
            let path = hold::normalize_abs(&file.path).map_err(|_| CoreDeny::BadPath)?;
            if stored.iter().any(|rule: &FileRule| rule.path == path) {
                return Err(CoreDeny::DuplicatePath);
            }
            stored.push(FileRule {
                path,
                read: file.read,
                write: file.write,
            });
        }
        Ok(Self { files: stored })
    }

    pub fn files(&self) -> &[FileRule] {
        &self.files
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreDeny {
    OwnerDenied,
    NotInManifest,
    BadPath,
    DuplicatePath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Deny(CoreDeny),
    Hold(HoldError),
    Adapter(String),
    /// A write grant has no mount in this slice. The port stays uncalled.
    WritableMountNotInThisSlice,
}

pub struct Core {
    manifest: Manifest,
    approval: Approval,
}

impl Core {
    pub fn new(manifest: Manifest, approval: Approval) -> Self {
        Self { manifest, approval }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Check a read grant. Call `SandboxPort` only when the check passes.
    pub fn apply_read(
        &self,
        file_path: &str,
        granted: &GrantedPath,
        tier: SandboxTier,
        port: &mut dyn SandboxPort,
    ) -> Result<PathHoldPlan, CoreError> {
        if self.approval != Approval::Allow {
            return Err(CoreError::Deny(CoreDeny::OwnerDenied));
        }
        let file =
            hold::normalize_abs(file_path).map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let guest = hold::normalize_abs(&granted.guest_dir)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let host = hold::normalize_abs(&granted.host_dir)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        if !file.starts_with(&format!("{guest}/")) {
            return Err(CoreError::Deny(CoreDeny::BadPath));
        }
        let allowed = self
            .manifest
            .files
            .iter()
            .any(|rule| rule.path == file && rule.read);
        if !allowed {
            return Err(CoreError::Deny(CoreDeny::NotInManifest));
        }
        let plan = hold::plan_granted_path(
            tier,
            &GrantedPath {
                host_dir: host,
                guest_dir: guest,
            },
        )
        .map_err(CoreError::Hold)?;
        port.apply_granted_path(&plan).map_err(CoreError::Adapter)?;
        Ok(plan)
    }

    /// Check a write grant. This slice has no writable mount, so the port stays uncalled.
    pub fn apply_write(
        &self,
        file_path: &str,
        _port: &mut dyn SandboxPort,
    ) -> Result<(), CoreError> {
        self.authorize_write(file_path).map_err(CoreError::Deny)?;
        Err(CoreError::WritableMountNotInThisSlice)
    }

    fn authorize_write(&self, file_path: &str) -> Result<(), CoreDeny> {
        if self.approval != Approval::Allow {
            return Err(CoreDeny::OwnerDenied);
        }
        let file = hold::normalize_abs(file_path).map_err(|_| CoreDeny::BadPath)?;
        let allowed = self
            .manifest
            .files
            .iter()
            .any(|rule| rule.path == file && rule.write);
        if allowed {
            Ok(())
        } else {
            Err(CoreDeny::NotInManifest)
        }
    }
}
