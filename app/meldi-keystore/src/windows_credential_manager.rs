// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Windows Credential Manager backend.
//! The `keyring` crate uses unsafe inside that crate.
//! This module adds no custom unsafe. It never logs a secret.

#![allow(dead_code)]

use crate::contract::{KeyName, KeystoreError, SecretBytes};

pub const BACKEND_NAME: &str = "credential-manager";

#[cfg(target_os = "windows")]
pub fn put(name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
    crate::os_store::put(name, secret)
}

#[cfg(target_os = "windows")]
pub fn get(name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    crate::os_store::get(name)
}

#[cfg(target_os = "windows")]
pub fn delete(name: &KeyName) -> Result<(), KeystoreError> {
    crate::os_store::delete(name)
}

#[cfg(not(target_os = "windows"))]
pub fn put(_name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(not(target_os = "windows"))]
pub fn get(_name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(not(target_os = "windows"))]
pub fn delete(_name: &KeyName) -> Result<(), KeystoreError> {
    Err(KeystoreError::UnsupportedOs)
}

#[cfg(test)]
mod tests {
    use super::BACKEND_NAME;
    use crate::contract::{KeyName, KeystoreError, SecretBytes};

    #[test]
    fn backend_name_is_credential_manager() {
        assert_eq!(BACKEND_NAME, "credential-manager");
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn other_os_returns_unsupported() {
        let name = KeyName::parse("openai/home").expect("name");
        let bytes = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        assert_eq!(super::put(&name, &bytes), Err(KeystoreError::UnsupportedOs));
        assert_eq!(super::get(&name), Err(KeystoreError::UnsupportedOs));
        assert_eq!(super::delete(&name), Err(KeystoreError::UnsupportedOs));
        let shown = format!("{}", KeystoreError::UnsupportedOs);
        assert!(!shown.contains("hidden-bytes-xyz"));
    }
}
