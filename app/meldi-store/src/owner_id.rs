// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Owner id files for the memory store.
//! The core does not export this. The page crate cannot call it.

use std::fs;
use std::io::Read;
use std::path::Path;

use meldi_core::MemoryError;

const OWNER_LEN: usize = 16;

pub(crate) fn load_owner_id(root: &Path) -> Result<[u8; OWNER_LEN], MemoryError> {
    ensure_dir(root)?;
    let config = root.join("config").join("owner-id");
    let meta = root.join("meta").join("owner-id");
    match (read_owner(&config)?, read_owner(&meta)?) {
        (None, None) => {
            let id = random_owner_id()?;
            write_owner(&config, &id)?;
            write_owner(&meta, &id)?;
            Ok(id)
        }
        (Some(config_id), Some(meta_id)) if config_id == meta_id => Ok(config_id),
        _ => Err(MemoryError::OwnerMismatch),
    }
}

pub(crate) fn ensure_dir(path: &Path) -> Result<(), MemoryError> {
    crate::host_fs::ensure_owner_dir(path).map_err(|_| MemoryError::Store)
}

fn random_owner_id() -> Result<[u8; OWNER_LEN], MemoryError> {
    let mut bytes = [0u8; OWNER_LEN];
    let mut file = fs::File::open("/dev/urandom").map_err(|_| MemoryError::Store)?;
    file.read_exact(&mut bytes)
        .map_err(|_| MemoryError::Store)?;
    Ok(bytes)
}

fn read_owner(path: &Path) -> Result<Option<[u8; OWNER_LEN]>, MemoryError> {
    crate::host_fs::ensure_owner_dir(path.parent().unwrap_or(path))
        .map_err(|_| MemoryError::Store)?;
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(MemoryError::Store),
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(MemoryError::Store),
        Ok(meta) if !crate::host_fs::single_link(&meta) => Err(MemoryError::Store),
        Ok(meta) if meta.len() != 16 => Err(MemoryError::OwnerMismatch),
        Ok(_) => {
            let mut file = crate::host_fs::open_regular(path).map_err(|_| MemoryError::Store)?;
            let meta = file.metadata().map_err(|_| MemoryError::Store)?;
            if meta.len() != 16 {
                return Err(MemoryError::OwnerMismatch);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = meta.permissions();
                perms.set_mode(0o600);
                file.set_permissions(perms)
                    .map_err(|_| MemoryError::Store)?;
            }
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)
                .map_err(|_| MemoryError::Store)?;
            let mut id = [0u8; OWNER_LEN];
            if bytes.len() != OWNER_LEN {
                return Err(MemoryError::OwnerMismatch);
            }
            id.copy_from_slice(&bytes);
            Ok(Some(id))
        }
    }
}

fn write_owner(path: &Path, id: &[u8; OWNER_LEN]) -> Result<(), MemoryError> {
    let parent = path.parent().ok_or(MemoryError::Store)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(MemoryError::Store)?;
    crate::host_fs::ensure_owner_dir(parent).map_err(|_| MemoryError::Store)?;
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.is_file() || !crate::host_fs::single_link(&meta) {
            return Err(MemoryError::Store);
        }
    }
    crate::host_fs::write_private_atomic(parent, name, id).map_err(|_| MemoryError::Store)?;
    crate::host_fs::fsync_dir(parent).map_err(|_| MemoryError::Store)
}
