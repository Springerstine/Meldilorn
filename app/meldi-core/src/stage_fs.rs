// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Std adapter for the staging port.
//! `stage` decides what to copy and what to delete. This file performs the file calls.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::stage::{NodeKind, StageError, StageFs};

pub(crate) struct StdStageFs;

impl StageFs for StdStageFs {
    fn kind(&self, path: &Path) -> Result<NodeKind, StageError> {
        match fs::symlink_metadata(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(NodeKind::Missing),
            Err(_) => Err(StageError::Failed),
            Ok(meta) if meta.file_type().is_symlink() => Ok(NodeKind::Symlink),
            Ok(meta) if meta.is_dir() => Ok(NodeKind::Directory),
            Ok(meta) if meta.is_file() => Ok(NodeKind::File {
                single_link: crate::owner_fs::single_link(&meta),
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

    fn ensure_dir(&self, dir: &Path) -> Result<(), StageError> {
        crate::owner_fs::ensure_owner_dir(dir).map_err(|_| StageError::Failed)
    }

    fn tighten_dir(&self, dir: &Path) -> Result<(), StageError> {
        crate::owner_fs::tighten_dir(dir).map_err(|_| StageError::Failed)
    }

    fn tighten_file(&self, path: &Path) -> Result<(), StageError> {
        crate::owner_fs::tighten_file(path).map_err(|_| StageError::Failed)
    }

    fn fsync_dir(&self, dir: &Path) -> Result<(), StageError> {
        crate::owner_fs::fsync_dir(dir).map_err(|_| StageError::Failed)
    }

    fn create_private(&self, path: &Path) -> Result<File, StageError> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
            options.custom_flags(crate::host_file::O_NOFOLLOW);
        }
        options.open(path).map_err(|_| StageError::Failed)
    }

    fn sync_file(&self, file: &File) -> Result<(), StageError> {
        file.sync_all().map_err(|_| StageError::Failed)
    }

    fn source_len(&self, file: &File) -> Result<u64, StageError> {
        let meta = file.metadata().map_err(|_| StageError::Failed)?;
        if !meta.is_file() || !crate::owner_fs::single_link(&meta) {
            return Err(StageError::Failed);
        }
        Ok(meta.len())
    }

    fn private_mode(&self, path: &Path) -> Result<(), StageError> {
        let meta = fs::symlink_metadata(path).map_err(|_| StageError::Failed)?;
        if meta.file_type().is_symlink() || !meta.is_file() || !crate::owner_fs::single_link(&meta)
        {
            return Err(StageError::Failed);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o777 != 0o600 {
                return Err(StageError::Failed);
            }
        }
        Ok(())
    }

    fn new_name(&self) -> Result<String, StageError> {
        let mut bytes = [0u8; 16];
        let mut random = File::open("/dev/urandom").map_err(|_| StageError::Failed)?;
        random
            .read_exact(&mut bytes)
            .map_err(|_| StageError::Failed)?;
        let mut name = String::from("staged-");
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for byte in bytes {
            name.push(HEX[(byte >> 4) as usize] as char);
            name.push(HEX[(byte & 0x0f) as usize] as char);
        }
        Ok(name)
    }
}

pub(crate) fn unlink_staged(path: &Path) {
    let _ = fs::remove_file(path);
}
