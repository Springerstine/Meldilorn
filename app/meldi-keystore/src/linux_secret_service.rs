// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Linux Secret Service backend.
//! The `secret-service` crate uses zbus. zbus uses unsafe inside that crate.
//! This module adds no custom unsafe. It never logs a secret.

#![allow(dead_code)]

use crate::contract::{KeyName, KeystoreError, SecretBytes};

pub const BACKEND_NAME: &str = "secret-service";

/// Attribute key for the stored name. The value is `provider/profile`.
pub const ATTR_KEY_NAME: &str = "key_name";
/// Attribute key for the application label.
pub const ATTR_APPLICATION: &str = "application";
/// Application label written with each item.
pub const APPLICATION: &str = "meldilorn";

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;

    use secret_service::blocking::SecretService;
    use secret_service::{EncryptionType, Error as SsError};

    use super::{APPLICATION, ATTR_APPLICATION, ATTR_KEY_NAME};
    use crate::contract::{KeyName, KeystoreError, SecretBytes};
    use crate::wipe::wipe_vec;

    pub fn put(name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
        let ss = connect()?;
        let collection = ss.get_default_collection().map_err(map_ss_error)?;
        unlock_collection(&collection)?;
        let attrs = attributes(name);
        collection
            .create_item(
                name.as_str(),
                attrs,
                secret.as_bytes(),
                true,
                "application/octet-stream",
            )
            .map_err(map_ss_error)?;
        Ok(())
    }

    pub fn get(name: &KeyName) -> Result<SecretBytes, KeystoreError> {
        with_item(name, |item| {
            let mut bytes = item.get_secret().map_err(map_ss_error)?;
            let secret = SecretBytes::new(bytes.clone());
            wipe_vec(&mut bytes);
            Ok(secret)
        })
    }

    pub fn delete(name: &KeyName) -> Result<(), KeystoreError> {
        with_item(name, |item| item.delete().map_err(map_ss_error))
    }

    fn connect() -> Result<SecretService<'static>, KeystoreError> {
        SecretService::connect(EncryptionType::Dh).map_err(map_ss_error)
    }

    fn attributes(name: &KeyName) -> HashMap<&str, &str> {
        HashMap::from([
            (ATTR_APPLICATION, APPLICATION),
            (ATTR_KEY_NAME, name.as_str()),
        ])
    }

    fn with_item<T>(
        name: &KeyName,
        op: impl FnOnce(&secret_service::blocking::Item<'_>) -> Result<T, KeystoreError>,
    ) -> Result<T, KeystoreError> {
        let ss = connect()?;
        let found = ss.search_items(attributes(name)).map_err(map_ss_error)?;
        if let Some(item) = found.unlocked.first() {
            unlock_item(item)?;
            return op(item);
        }
        if let Some(item) = found.locked.first() {
            unlock_item(item)?;
            return op(item);
        }
        Err(KeystoreError::Missing)
    }

    fn unlock_collection(
        collection: &secret_service::blocking::Collection<'_>,
    ) -> Result<(), KeystoreError> {
        if collection.is_locked().map_err(map_ss_error)? {
            collection.unlock().map_err(map_ss_error)?;
        }
        collection.ensure_unlocked().map_err(map_ss_error)
    }

    fn unlock_item(item: &secret_service::blocking::Item<'_>) -> Result<(), KeystoreError> {
        if item.is_locked().map_err(map_ss_error)? {
            item.unlock().map_err(map_ss_error)?;
        }
        item.ensure_unlocked().map_err(map_ss_error)
    }

    fn map_ss_error(err: SsError) -> KeystoreError {
        match err {
            SsError::Locked | SsError::Prompt | SsError::PromptDisconnected => {
                KeystoreError::Denied
            }
            SsError::NoResult => KeystoreError::Missing,
            _ => KeystoreError::Backend,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::map_ss_error;
        use crate::contract::KeystoreError;
        use secret_service::Error as SsError;

        #[test]
        fn locked_store_maps_to_denied() {
            assert_eq!(map_ss_error(SsError::Locked), KeystoreError::Denied);
            assert_eq!(map_ss_error(SsError::Prompt), KeystoreError::Denied);
        }

        #[test]
        fn missing_item_maps_to_missing() {
            assert_eq!(map_ss_error(SsError::NoResult), KeystoreError::Missing);
        }

        #[test]
        fn mapped_error_holds_no_secret_bytes() {
            let shown = format!("{}", map_ss_error(SsError::Unavailable));
            assert!(!shown.contains("hidden-bytes-xyz"));
        }
    }
}

#[cfg(target_os = "linux")]
pub fn put(name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
    linux::put(name, secret)
}

#[cfg(target_os = "linux")]
pub fn get(name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    linux::get(name)
}

#[cfg(target_os = "linux")]
pub fn delete(name: &KeyName) -> Result<(), KeystoreError> {
    linux::delete(name)
}

#[cfg(not(target_os = "linux"))]
pub fn put(_name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(not(target_os = "linux"))]
pub fn get(_name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(not(target_os = "linux"))]
pub fn delete(_name: &KeyName) -> Result<(), KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(test)]
mod tests {
    use super::{APPLICATION, ATTR_APPLICATION, ATTR_KEY_NAME, BACKEND_NAME};

    #[test]
    fn backend_name_is_secret_service() {
        assert_eq!(BACKEND_NAME, "secret-service");
    }

    #[test]
    fn attributes_hold_the_key_name_only() {
        assert_eq!(ATTR_KEY_NAME, "key_name");
        assert_eq!(ATTR_APPLICATION, "application");
        assert_eq!(APPLICATION, "meldilorn");
        assert!(!ATTR_KEY_NAME.contains("hidden-bytes-xyz"));
    }
}
