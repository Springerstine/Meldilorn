// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Host staging adapter. The core keeps the port. This file does the file calls.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use meldi_core::{NodeKind, StageError, StageFs};

use crate::host_fs;

pub struct HostStageFs;

impl StageFs for HostStageFs {
    fn kind(&self, path: &Path) -> Result<NodeKind, StageError> {
        match fs::symlink_metadata(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(NodeKind::Missing),
            Err(_) => Err(StageError::Failed),
            Ok(meta) if meta.file_type().is_symlink() => Ok(NodeKind::Symlink),
            Ok(meta) if meta.is_dir() => Ok(NodeKind::Directory),
            Ok(meta) if meta.is_file() => Ok(NodeKind::File {
                single_link: host_fs::single_link(&meta),
            }),
            Ok(_) => Ok(NodeKind::Other),
        }
    }

    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, StageError> {
        let entries = fs::read_dir(dir).map_err(|_| StageError::Failed)?;
        let mut paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| StageError::Failed)?;
            paths.push(entry.path());
        }
        Ok(paths)
    }

    fn remove(&self, path: &Path) -> Result<(), StageError> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(StageError::Failed),
        }
    }

    fn remove_dir(&self, path: &Path) -> Result<(), StageError> {
        match fs::remove_dir(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(StageError::Failed),
        }
    }

    fn ensure_dir(&self, dir: &Path) -> Result<(), StageError> {
        host_fs::ensure_owner_dir(dir).map_err(|_| StageError::Failed)
    }

    fn tighten_dir(&self, dir: &Path) -> Result<(), StageError> {
        host_fs::tighten_dir(dir).map_err(|_| StageError::Failed)
    }

    fn tighten_file(&self, path: &Path) -> Result<(), StageError> {
        host_fs::tighten_file(path).map_err(|_| StageError::Failed)
    }

    fn fsync_dir(&self, dir: &Path) -> Result<(), StageError> {
        host_fs::fsync_dir(dir).map_err(|_| StageError::Failed)
    }

    fn create_private(&self, path: &Path) -> Result<File, StageError> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
            options.custom_flags(host_fs::nofollow_flag());
        }
        options.open(path).map_err(|_| StageError::Failed)
    }

    fn source_len(&self, file: &File) -> Result<u64, StageError> {
        let meta = file.metadata().map_err(|_| StageError::Failed)?;
        if !meta.is_file() || !host_fs::single_link(&meta) {
            return Err(StageError::Failed);
        }
        Ok(meta.len())
    }

    fn private_mode(&self, path: &Path) -> Result<(), StageError> {
        let file = host_fs::open_nofollow(path).map_err(|_| StageError::Failed)?;
        let meta = file.metadata().map_err(|_| StageError::Failed)?;
        if meta.file_type().is_symlink() || !meta.is_file() || !host_fs::single_link(&meta) {
            return Err(StageError::Failed);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = meta.permissions().mode() & 0o777;
            if mode != 0o600 && mode != 0o400 {
                return Err(StageError::Failed);
            }
        }
        Ok(())
    }

    fn new_name(&self) -> Result<String, StageError> {
        Ok(format!("staged-{}", self.new_id()?))
    }

    fn new_id(&self) -> Result<String, StageError> {
        let mut bytes = [0u8; 16];
        let mut random = File::open("/dev/urandom").map_err(|_| StageError::Failed)?;
        random
            .read_exact(&mut bytes)
            .map_err(|_| StageError::Failed)?;
        let mut name = String::with_capacity(32);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for byte in bytes {
            name.push(HEX[(byte >> 4) as usize] as char);
            name.push(HEX[(byte & 0x0f) as usize] as char);
        }
        Ok(name)
    }

    fn try_lock(&self, path: &Path) -> Result<Option<File>, StageError> {
        host_fs::try_lock_file(path).map_err(|_| StageError::Failed)
    }

    #[cfg(target_os = "linux")]
    fn runtime_base_ok(&self, path: &Path) -> bool {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return false;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return false;
        }
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if meta.permissions().mode() & 0o077 != 0 {
            return false;
        }
        let Ok(text) = fs::read_to_string("/proc/self/status") else {
            return false;
        };
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("Uid:") else {
                continue;
            };
            let mut parts = rest.split_whitespace();
            let Some(_real) = parts.next() else {
                return false;
            };
            let Ok(euid) = parts.next().unwrap_or("").parse::<u32>() else {
                return false;
            };
            return meta.uid() == euid;
        }
        false
    }
}

pub fn staging_dir() -> Result<PathBuf, StageError> {
    meldi_core::staging_dir()
}

pub fn init_staging(dir: &Path) -> Result<(), StageError> {
    meldi_core::init_with(&HostStageFs, dir)
}

pub fn stage_checked_fd(
    source: &meldi_core::OpenedGrant,
    dir: &Path,
    max_bytes: u64,
) -> Result<meldi_core::StagedCopy, StageError> {
    meldi_core::stage_with_port(&HostStageFs, source, dir, max_bytes)
}

#[cfg(test)]
mod tests {
    use super::stage_checked_fd;
    use meldi_core::{Approval, Core, FileRule, Manifest};
    use std::io::Write;

    #[test]
    fn the_host_adapter_copies_the_checked_grant_and_drop_deletes_it() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-host-stage-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        let source_path = root.join("source.txt");
        std::fs::write(&source_path, b"host-bytes").expect("source");
        let host = source_path.to_str().expect("utf8");
        let guest = "/granted/source.txt";
        let manifest = Manifest::new(vec![FileRule {
            path: guest.to_string(),
            read: true,
            write: false,
        }])
        .expect("manifest");
        let mut core = Core::new(manifest);
        let grant = core
            .open_checked_read(Approval::Allow, guest, host)
            .expect("grant");
        let staged = stage_checked_fd(&grant, &root.join("staging"), 64).expect("stage");
        let mut writer = std::fs::OpenOptions::new()
            .append(true)
            .open(&source_path)
            .expect("append");
        writer.write_all(b"-more").expect("edit");
        assert_eq!(std::fs::read(staged.path()).expect("staged"), b"host-bytes");
        assert_eq!(
            std::fs::read(&source_path).expect("source"),
            b"host-bytes-more"
        );
        let path = staged.path().to_path_buf();
        drop(staged);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
