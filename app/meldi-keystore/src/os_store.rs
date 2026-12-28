// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Shared Windows and macOS store helper.
//! `keyring` uses unsafe inside that crate. This module adds no custom unsafe.
//! Error mapping never copies secret bytes into a `KeystoreError`.

#![cfg(any(target_os = "windows", target_os = "macos"))]
#![allow(dead_code)]

use crate::contract::{KeyName, KeystoreError, SecretBytes};
use crate::wipe::wipe_vec;

/// Service label in the OS store. The user name is the key name.
pub const SERVICE: &str = "meldilorn";

pub fn put(name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
    let entry = entry(name)?;
    entry
        .set_secret(secret.as_bytes())
        .map_err(map_keyring_error)
}

pub fn get(name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    let entry = entry(name)?;
    match entry.get_secret() {
        Ok(mut bytes) => {
            let secret = SecretBytes::new(bytes.clone());
            wipe_vec(&mut bytes);
            Ok(secret)
        }
        Err(err) => Err(map_keyring_error(err)),
    }
}

pub fn delete(name: &KeyName) -> Result<(), KeystoreError> {
    let entry = entry(name)?;
    entry.delete_credential().map_err(map_keyring_error)
}

fn entry(name: &KeyName) -> Result<keyring::v1::Entry, KeystoreError> {
    keyring::v1::Entry::new(SERVICE, name.as_str()).map_err(map_keyring_error)
}

fn map_keyring_error(err: keyring::v1::Error) -> KeystoreError {
    match err {
        keyring::v1::Error::NoEntry => KeystoreError::Missing,
        keyring::v1::Error::NoStorageAccess(_) => KeystoreError::Denied,
        _ => KeystoreError::Backend,
    }
}

#[cfg(test)]
mod tests {
    use super::{map_keyring_error, SERVICE};
    use crate::contract::KeystoreError;

    #[test]
    fn service_label_is_meldilorn() {
        assert_eq!(SERVICE, "meldilorn");
    }

    #[test]
    fn missing_entry_maps_to_missing() {
        assert_eq!(
            map_keyring_error(keyring::v1::Error::NoEntry),
            KeystoreError::Missing
        );
    }

    #[test]
    fn mapped_error_holds_no_secret_bytes() {
        let err = map_keyring_error(keyring::v1::Error::BadEncoding(
            b"hidden-bytes-xyz".to_vec(),
        ));
        assert_eq!(err, KeystoreError::Backend);
        let shown = format!("{err}");
        assert!(!shown.contains("hidden-bytes-xyz"));
    }
}
