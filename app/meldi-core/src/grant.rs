// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core permission check. `SandboxPort` runs only after this check passes.
//! The core stores the read approval. `apply_read` takes a grant id.
//! The mount source is the granted host file.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;

use crate::hold::{self, HoldError, PathHold, PathHoldPlan, SandboxTier};
use crate::host_file;
use crate::port::{NopPort, SandboxPort};

/// One file rule. `path` is a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_file_rule() {
///     needs_debug::<meldi_core::FileRule>();
/// }
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct FileRule {
    pub path: String,
    pub read: bool,
    pub write: bool,
}

/// The manifest. Each rule holds a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_manifest() {
///     needs_debug::<meldi_core::Manifest>();
/// }
/// ```
#[derive(Clone, PartialEq, Eq)]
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

/// Id of one read approval stored on the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GrantId(u64);

impl GrantId {
    #[cfg(test)]
    pub(crate) fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Clone)]
struct ReadRecord {
    approval: Approval,
    file_path: String,
    host_file: String,
}

/// The core opened the granted host file. The plan is read-only.
/// The plan holds a host path. This type does not implement `Debug`.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// fn check_opened_grant() {
///     needs_debug::<meldi_core::OpenedGrant>();
/// }
/// ```
///
/// A normal build has no `from_checked_file`.
///
/// ```compile_fail
/// fn sneak(file: std::fs::File) {
///     let _grant = meldi_core::OpenedGrant::from_checked_file(file);
/// }
/// ```
pub struct OpenedGrant {
    plan: PathHoldPlan,
    file: File,
}

impl OpenedGrant {
    #[cfg(test)]
    pub(crate) fn from_checked_file(file: File) -> Self {
        let plan = hold::plan_granted_path(
            SandboxTier::Container,
            "/var/grant/ok.txt",
            "/granted/ok.txt",
        )
        .expect("plan");
        Self { plan, file }
    }

    pub fn plan(&self) -> &PathHoldPlan {
        &self.plan
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    pub fn file_mut(&mut self) -> &mut File {
        &mut self.file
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
    EmptyManifest,
    OfflineOnly,
}

/// Hook for a later module network grant. The manifest has file rules only today.
/// `Core` does not call this in its approval path.
pub fn check_network_grant(offline_only: bool) -> Result<(), CoreDeny> {
    if offline_only {
        Err(CoreDeny::OfflineOnly)
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Deny(CoreDeny),
    Hold(HoldError),
    /// The adapter failed. The adapter string is dropped. It can hold a host path.
    Adapter,
    /// The tier does not hold the granted file read-only. The port stays uncalled.
    HoldNotReadOnly,
    /// `host_path` is not the owner-approved host file. The port stays uncalled.
    HostPathNotApproved,
    /// The host path is a directory form or a directory. The port stays uncalled.
    HostIsDirectory,
    /// The host path is not a regular file. The port stays uncalled.
    HostNotAFile,
    /// The host file has another hard link. Another name can change the same bytes.
    /// Remove the extra name, or copy the bytes to a new file that has one name.
    /// The port stays uncalled.
    HostHasHardLink,
    /// No approval is stored for this id. The port stays uncalled.
    UnknownGrant,
    /// A symlink resolves outside the grant directory. The port stays uncalled.
    SymlinkLeavesGrant,
    /// A symlink stays in the grant and is not the granted file. The port stays uncalled.
    SymlinkInsideGrant,
    /// The canonical path is not the granted file. The port stays uncalled.
    CanonicalPathOutside,
    /// The opened file is not the file that was checked. The dev or inode changed.
    /// The port stays uncalled.
    HostInodeChanged,
    /// This host is not unix. The open does not run the unix checks.
    /// The port stays uncalled.
    HostPlatformUnsupported,
    /// The grant id counter cannot advance. The port stays uncalled.
    GrantIdsExhausted,
    /// The host file is missing. The port stays uncalled.
    HostFileMissing,
    /// The host file could not be opened. The port stays uncalled.
    HostFileUnreadable,
    /// A write grant has no mount in this slice. The port stays uncalled.
    WritableMountNotInThisSlice,
}

impl fmt::Display for CoreDeny {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CoreDeny::OwnerDenied => "the owner denied this grant",
            CoreDeny::NotInManifest => "the path is not in the manifest",
            CoreDeny::BadPath => "bad granted path",
            CoreDeny::DuplicatePath => "the manifest repeats a path",
            CoreDeny::EmptyManifest => "the manifest is empty",
            CoreDeny::OfflineOnly => "this profile stays on this computer",
        })
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Deny(reason) => write!(f, "{reason}"),
            CoreError::Hold(err) => write!(f, "{err}"),
            CoreError::Adapter => f.write_str("the sandbox adapter failed"),
            CoreError::HoldNotReadOnly => f.write_str("the hold is not read-only"),
            CoreError::HostPathNotApproved => {
                f.write_str("the host path is not the approved file")
            }
            CoreError::HostIsDirectory => f.write_str("the host path is a directory"),
            CoreError::HostNotAFile => f.write_str("the host path is not a regular file"),
            CoreError::HostHasHardLink => f.write_str(
                "the host file has another hard link. Another name can change the same bytes. Remove the extra name, or copy the bytes to a new file that has one name.",
            ),
            CoreError::UnknownGrant => f.write_str("no approval is stored for this grant id"),
            CoreError::SymlinkLeavesGrant => {
                f.write_str("a symlink resolves outside the grant directory")
            }
            CoreError::SymlinkInsideGrant => {
                f.write_str("a symlink stays in the grant and is not the granted file")
            }
            CoreError::CanonicalPathOutside => {
                f.write_str("the canonical path is not the granted file")
            }
            CoreError::HostInodeChanged => {
                f.write_str("the opened file is not the file that was checked")
            }
            CoreError::HostPlatformUnsupported => {
                f.write_str("this host is not unix. The open does not run")
            }
            CoreError::GrantIdsExhausted => f.write_str("the grant id counter cannot advance"),
            CoreError::HostFileMissing => f.write_str("the host file is missing"),
            CoreError::HostFileUnreadable => f.write_str("the host file could not be opened"),
            CoreError::WritableMountNotInThisSlice => {
                f.write_str("a write grant has no mount in this slice")
            }
        }
    }
}

pub struct Core {
    manifest: Manifest,
    reads: BTreeMap<GrantId, ReadRecord>,
    /// Used by `record_read`. A non-test build has no other caller yet.
    #[cfg_attr(not(test), allow(dead_code))]
    next_grant: u64,
}

impl Core {
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            reads: BTreeMap::new(),
            next_grant: 1,
        }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Store one read approval. Only this crate can store an Allow record.
    /// A non-test build has no other caller yet.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn record_read(
        &mut self,
        approval: Approval,
        file_path: &str,
        host_file: &str,
    ) -> Result<GrantId, CoreError> {
        let next = self
            .next_grant
            .checked_add(1)
            .ok_or(CoreError::GrantIdsExhausted)?;
        let id = GrantId(self.next_grant);
        self.next_grant = next;
        self.reads.insert(
            id,
            ReadRecord {
                approval,
                file_path: file_path.to_string(),
                host_file: host_file.to_string(),
            },
        );
        Ok(id)
    }

    #[cfg(test)]
    pub(crate) fn testing_set_next_grant(&mut self, next: u64) {
        self.next_grant = next;
    }

    /// Check one stored read grant. Open the host file only for a read-only hold.
    pub fn apply_read(
        &self,
        grant_id: GrantId,
        host_path: &str,
        tier: SandboxTier,
    ) -> Result<OpenedGrant, CoreError> {
        let mut adapter = crate::container::ContainerAdapter;
        self.apply_read_to(grant_id, host_path, tier, &mut adapter)
    }

    /// Open a host file for a copy from a grant the owner already recorded.
    /// A missing grant or a deny fails closed.
    /// This method does not call the sandbox adapter and does not emit a mount.
    /// No public owner-approval entry exists yet, so this stays on the test path.
    #[cfg(test)]
    pub(crate) fn open_checked_read(
        &self,
        grant_id: GrantId,
        host_path: &str,
    ) -> Result<OpenedGrant, CoreError> {
        self.checked_open(grant_id, host_path, SandboxTier::Container)
    }

    pub(crate) fn apply_read_to(
        &self,
        grant_id: GrantId,
        host_path: &str,
        tier: SandboxTier,
        port: &mut dyn SandboxPort,
    ) -> Result<OpenedGrant, CoreError> {
        let opened = self.checked_open(grant_id, host_path, tier)?;
        let plan = hold::bind_checked_fd(opened.plan, &opened.file).map_err(CoreError::Hold)?;
        port.apply_granted_path(&plan)
            .map_err(|_| CoreError::Adapter)?;
        Ok(OpenedGrant {
            plan,
            file: opened.file,
        })
    }

    fn checked_open(
        &self,
        grant_id: GrantId,
        host_path: &str,
        tier: SandboxTier,
    ) -> Result<OpenedGrant, CoreError> {
        let Some(record) = self.reads.get(&grant_id) else {
            return Err(CoreError::UnknownGrant);
        };
        let record = record.clone();
        if record.approval != Approval::Allow {
            return Err(CoreError::Deny(CoreDeny::OwnerDenied));
        }
        if hold::is_directory_form(host_path) || hold::is_directory_form(&record.host_file) {
            return Err(CoreError::HostIsDirectory);
        }
        let file = hold::normalize_abs(&record.file_path)
            .map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let host =
            hold::normalize_abs(host_path).map_err(|_| CoreError::Deny(CoreDeny::BadPath))?;
        let approved = hold::normalize_abs(&record.host_file)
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
        let opened = host_file::open_granted_host(&host)?;
        Ok(OpenedGrant {
            plan,
            file: opened.file,
        })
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
