// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core permission check. The adapter runs only after this check passes.

use crate::manifest::{check_secret_name, normalize_path, Manifest, Network};
use crate::port::SandboxPort;
use crate::report::TierReport;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    ReadFile { path: String },
    WriteFile { path: String },
    Network { host: String },
    Shell,
    Secret { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    Allow,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreDeny {
    OwnerDenied,
    NotInManifest,
    BadPath,
    BadSecretName,
}

#[derive(Debug)]
pub enum CoreError {
    Deny(CoreDeny),
    Adapter(String),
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

    pub fn authorize(&self, grant: &Grant) -> Result<(), CoreDeny> {
        if self.approval != Approval::Allow {
            return Err(CoreDeny::OwnerDenied);
        }
        match grant {
            Grant::ReadFile { path } => self.allow_file(path, true),
            Grant::WriteFile { path } => self.allow_file(path, false),
            Grant::Network { host } => match &self.manifest.network {
                Network::None => Err(CoreDeny::NotInManifest),
                Network::Hosts(hosts) if hosts.iter().any(|item| item == host) => Ok(()),
                Network::Hosts(_) => Err(CoreDeny::NotInManifest),
            },
            Grant::Shell => {
                if self.manifest.shell {
                    Ok(())
                } else {
                    Err(CoreDeny::NotInManifest)
                }
            }
            Grant::Secret { name } => {
                check_secret_name(name)?;
                if self.manifest.secrets.iter().any(|item| item == name) {
                    Ok(())
                } else {
                    Err(CoreDeny::NotInManifest)
                }
            }
        }
    }

    fn allow_file(&self, path: &str, read: bool) -> Result<(), CoreDeny> {
        let path = normalize_path(path)?;
        let allowed = self
            .manifest
            .files
            .iter()
            .any(|file| file.path == path && if read { file.read } else { file.write });
        if allowed {
            Ok(())
        } else {
            Err(CoreDeny::NotInManifest)
        }
    }

    /// Check one grant. Call the adapter only when the check passes.
    pub fn apply(&self, grant: &Grant, port: &mut dyn SandboxPort) -> Result<(), CoreError> {
        self.authorize(grant).map_err(CoreError::Deny)?;
        port.apply(grant).map_err(CoreError::Adapter)
    }

    /// Check every grant in the manifest. Start the module only when all pass.
    pub fn start(&self, port: &mut dyn SandboxPort) -> Result<TierReport, CoreError> {
        if self.approval != Approval::Allow {
            return Err(CoreError::Deny(CoreDeny::OwnerDenied));
        }
        for grant in self.declared_grants().map_err(CoreError::Deny)? {
            self.authorize(&grant).map_err(CoreError::Deny)?;
        }
        port.start(&self.manifest).map_err(CoreError::Adapter)
    }

    fn declared_grants(&self) -> Result<Vec<Grant>, CoreDeny> {
        let mut grants = Vec::new();
        for file in &self.manifest.files {
            if file.read {
                grants.push(Grant::ReadFile {
                    path: file.path.clone(),
                });
            }
            if file.write {
                grants.push(Grant::WriteFile {
                    path: file.path.clone(),
                });
            }
        }
        if let Network::Hosts(hosts) = &self.manifest.network {
            for host in hosts {
                grants.push(Grant::Network { host: host.clone() });
            }
        }
        if self.manifest.shell {
            grants.push(Grant::Shell);
        }
        for name in &self.manifest.secrets {
            check_secret_name(name)?;
            grants.push(Grant::Secret { name: name.clone() });
        }
        Ok(grants)
    }
}
