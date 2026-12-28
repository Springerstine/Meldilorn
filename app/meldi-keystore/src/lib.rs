// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! OS password store. Wave 0 freezes the backends and the redaction rule.
//! Linux: Secret Service. Windows: Credential Manager. macOS: Keychain.
//! This crate does not write a secret to a profile file or a log.
//! Wave 2-A fills the backends.
//!
//! OS keychain crates may need `unsafe` inside those third-party crates.
//! Keep that dependency in this crate only. Do not add custom `unsafe`.
//! `meldi-core` must not depend on this crate.

mod contract;
mod linux_secret_service;
mod macos_keychain;
mod redact;
mod windows_credential_manager;

pub use contract::{KeyName, KeystoreError, KeystorePort, SecretBytes};
pub use redact::redact_secret;

/// Active backend name for this compile target.
pub fn backend_name() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        linux_secret_service::BACKEND_NAME
    }
    #[cfg(target_os = "windows")]
    {
        windows_credential_manager::BACKEND_NAME
    }
    #[cfg(target_os = "macos")]
    {
        macos_keychain::BACKEND_NAME
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        "unsupported"
    }
}

/// Wave 0 stub store. Wave 2-A fills the OS backends.
pub struct OsKeystore;

impl KeystorePort for OsKeystore {
    fn put(&mut self, name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
        dispatch_put(name, secret)
    }

    fn get(&self, name: &KeyName) -> Result<SecretBytes, KeystoreError> {
        dispatch_get(name)
    }

    fn delete(&mut self, name: &KeyName) -> Result<(), KeystoreError> {
        dispatch_delete(name)
    }
}

fn dispatch_put(name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
    #[cfg(target_os = "linux")]
    {
        linux_secret_service::put(name, secret)
    }
    #[cfg(target_os = "windows")]
    {
        windows_credential_manager::put(name, secret)
    }
    #[cfg(target_os = "macos")]
    {
        macos_keychain::put(name, secret)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (name, secret);
        Err(KeystoreError::UnsupportedOs)
    }
}

fn dispatch_get(name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    #[cfg(target_os = "linux")]
    {
        linux_secret_service::get(name)
    }
    #[cfg(target_os = "windows")]
    {
        windows_credential_manager::get(name)
    }
    #[cfg(target_os = "macos")]
    {
        macos_keychain::get(name)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = name;
        Err(KeystoreError::UnsupportedOs)
    }
}

fn dispatch_delete(name: &KeyName) -> Result<(), KeystoreError> {
    #[cfg(target_os = "linux")]
    {
        linux_secret_service::delete(name)
    }
    #[cfg(target_os = "windows")]
    {
        windows_credential_manager::delete(name)
    }
    #[cfg(target_os = "macos")]
    {
        macos_keychain::delete(name)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = name;
        Err(KeystoreError::UnsupportedOs)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        backend_name, redact_secret, KeyName, KeystoreError, KeystorePort, OsKeystore, SecretBytes,
    };

    #[test]
    fn linux_backend_is_secret_service() {
        #[cfg(target_os = "linux")]
        assert_eq!(backend_name(), "secret-service");
        #[cfg(target_os = "windows")]
        assert_eq!(backend_name(), "credential-manager");
        #[cfg(target_os = "macos")]
        assert_eq!(backend_name(), "keychain");
    }

    #[test]
    fn stub_store_fails_closed_and_redacts() {
        let name = KeyName::parse("openai/home").expect("name");
        let secret = SecretBytes::new(b"secret-value-xyz".to_vec());
        let mut store = OsKeystore;
        assert_eq!(store.put(&name, &secret), Err(KeystoreError::Stub));
        assert_eq!(store.get(&name), Err(KeystoreError::Stub));
        let shown = redact_secret(&secret);
        assert!(!shown.contains("secret-value-xyz"));
        assert_eq!(shown, "<redacted>");
    }

    #[test]
    fn crate_forbids_unsafe() {
        let lib = include_str!("lib.rs");
        assert!(lib.contains("#![forbid(unsafe_code)]"));
    }
}
