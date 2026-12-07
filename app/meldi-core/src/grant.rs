// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core permission check. `SandboxPort` runs only after this check passes.
//! Approval sits on the grant. The mount source is the granted host file.

use crate::hold::{self, HoldError, PathHold, PathHoldPlan, SandboxTier};
use crate::port::{NopPort, SandboxPort};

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
        if files.is_empty() {
            return Err(CoreDeny::EmptyManifest);
        }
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

/// One read request. `approval` belongs to this grant.
/// `approved_host_file` is the only host file the owner approved.
/// `host_path` must be that exact path. A directory form is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadGrant {
    pub approval: Approval,
    pub file_path: String,
    pub approved_host_file: String,
    pub host_path: String,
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
    EmptyManifest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Deny(CoreDeny),
    Hold(HoldError),
    Adapter(String),
    /// The tier does not hold the granted file read-only. The port stays uncalled.
    HoldNotReadOnly,
    /// `host_path` is not the owner-approved host file. The port stays uncalled.
    HostPathNotApproved,
    /// `host_path` or the approved path is a directory form. The port stays uncalled.
    HostIsDirectory,
    /// A write grant has no mount in this slice. The port stays uncalled.
    WritableMountNotInThisSlice,
}

pub struct Core {
    manifest: Manifest,
}

impl Core {
    pub fn new(manifest: Manifest) -> Self {
        Self { manifest }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Check one read grant. Call `SandboxPort` only for a read-only file mount.
    pub fn apply_read(
        &self,
        grant: &ReadGrant,
        tier: SandboxTier,
    ) -> Result<PathHoldPlan, CoreError> {
        self.apply_read_to(grant, tier, &mut NopPort)
    }

    pub(crate) fn apply_read_to(
        &self,
        grant: &ReadGrant,
        tier: SandboxTier,
        port: &mut dyn SandboxPort,
    ) -> Result<PathHoldPlan, CoreError> {
        if grant.approval != Approval::Allow {
            return Err(CoreError::Deny(CoreDeny::OwnerDenied));
        }
        if hold::is_directory_form(&grant.host_path)
            || hold::is_directory_form(&grant.approved_host_file)
        {
            return Err(CoreError::HostIsDirectory);
        }
        let file = hold::normalize_abs(&grant.file_path)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let host = hold::normalize_abs(&grant.host_path)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let approved = hold::normalize_abs(&grant.approved_host_file)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        if host != approved {
            return Err(CoreError::HostPathNotApproved);
        }
        let allowed = self
            .manifest
            .files
            .iter()
            .any(|rule| rule.path == file && rule.read);
        if !allowed {
            return Err(CoreError::Deny(CoreDeny::NotInManifest));
        }
        let plan = hold::plan_granted_path(tier, &host, &file).map_err(CoreError::Hold)?;
        if plan.hold() != PathHold::ReadOnly {
            return Err(CoreError::HoldNotReadOnly);
        }
        port.apply_granted_path(&plan).map_err(CoreError::Adapter)?;
        Ok(plan)
    }

    /// Check a write grant. This slice has no writable mount, so the port stays uncalled.
    pub fn apply_write(&self, approval: Approval, file_path: &str) -> Result<(), CoreError> {
        self.apply_write_to(approval, file_path, &mut NopPort)
    }

    pub(crate) fn apply_write_to(
        &self,
        approval: Approval,
        file_path: &str,
        _port: &mut dyn SandboxPort,
    ) -> Result<(), CoreError> {
        self.authorize_write(approval, file_path)
            .map_err(CoreError::Deny)?;
        Err(CoreError::WritableMountNotInThisSlice)
    }

    fn authorize_write(&self, approval: Approval, file_path: &str) -> Result<(), CoreDeny> {
        if approval != Approval::Allow {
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
