// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Persist the sharing-gate bytes. The page crate does not call this module.

use std::io::{self, Read};
use std::path::Path;

use meldi_core::{ShareDeny, ShareGate};

use crate::host_fs::{self, open_regular};

/// The share file read stops at this size. A longer file is unreadable.
const SHARE_STATE_CAP: usize = 1_048_576;

pub fn save_share_state(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > SHARE_STATE_CAP {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "share state is too large",
        ));
    }
    host_fs::ensure_owner_dir(dir)?;
    host_fs::write_private_atomic(dir, "share-state", bytes)
}

pub fn load_share_state(dir: &Path) -> io::Result<Vec<u8>> {
    let mut file = open_regular(&dir.join("share-state"))?;
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        if bytes.len().saturating_add(read) > SHARE_STATE_CAP {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "share state is too large",
            ));
        }
        bytes.extend_from_slice(&buf[..read]);
    }
    Ok(bytes)
}

/// A missing file, a long file, or a bad record is `RulesUnreadable`.
pub fn load_share_gate(
    dir: &Path,
    audit: Box<dyn meldi_core::AuditPort>,
) -> Result<ShareGate, ShareDeny> {
    let bytes = load_share_state(dir).map_err(|_| ShareDeny::RulesUnreadable)?;
    ShareGate::from_bytes(&bytes, audit)
}

#[cfg(test)]
mod tests {
    use super::{load_share_state, save_share_state};
    use meldi_core::{AuditError, AuditPort, AuditRow, ShareChoice, ShareGate, ShareParts};

    struct StoreAudit;

    impl AuditPort for StoreAudit {
        fn append(&mut self, _row: AuditRow) -> Result<(), AuditError> {
            Ok(())
        }
    }

    #[test]
    fn the_store_round_trips_the_gate_without_the_page_crate() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("meldi-share-{nanos}"));
        let mut gate = ShareGate::new(
            ShareParts {
                owner: [9u8; 16],
                source_profile: "source".to_string(),
                scope: "notes".to_string(),
            },
            Box::new(StoreAudit),
        )
        .expect("gate");
        let owner = meldi_core::owner_id_from_bytes(&[9u8; 16]);
        gate.approve(&owner, "receiver", &[8u8; 16])
            .expect("approve");
        gate.put(&owner, "held").expect("put");
        gate.turn_off(&owner).expect("off");
        save_share_state(&dir, &gate.to_bytes().expect("bytes")).expect("save");
        let loaded = load_share_state(&dir).expect("load");
        let mut again = ShareGate::from_bytes(&loaded, Box::new(StoreAudit)).expect("bytes");
        again.choose(&owner, ShareChoice::Cancel).expect("cancel");
        assert!(!again.pending_open());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
