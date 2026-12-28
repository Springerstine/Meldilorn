// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! OS password store.
//! Linux: Secret Service. Windows: Credential Manager. macOS: Keychain.
//! This crate does not write a secret to a profile file or a log.
//!
//! OS keychain crates may need `unsafe` inside those third-party crates.
//! Linux uses `secret-service` 6.0.0. Windows and macOS use `keyring` 4.2.0.
//! Keep those dependencies in this crate only. Do not add custom `unsafe`.
//! `meldi-core` must not depend on this crate.
//! The later merge adds the new crates to `app/Cargo.lock`.

mod contract;
mod linux_secret_service;
mod macos_keychain;
mod memory;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod os_store;
mod redact;
mod windows_credential_manager;
mod wipe;

pub use contract::{KeyName, KeystoreError, KeystorePort, SecretBytes};
pub use memory::MemoryKeystore;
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

/// OS password store for this compile target.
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
        backend_name, redact_secret, KeyName, KeystoreError, KeystorePort, MemoryKeystore,
        SecretBytes,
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
    fn memory_store_round_trip_and_redacts() {
        let name = KeyName::parse("openai/home").expect("name");
        let bytes = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        let mut store = MemoryKeystore::new();
        store.put(&name, &bytes).expect("put");
        let got = store.get(&name).expect("get");
        assert_eq!(got.as_bytes(), b"hidden-bytes-xyz");
        let shown = redact_secret(&got);
        assert!(!shown.contains("hidden-bytes-xyz"));
        assert_eq!(shown, "<redacted>");
        store.delete(&name).expect("delete");
        assert_eq!(store.get(&name), Err(KeystoreError::Missing));
    }

    #[test]
    fn crate_forbids_unsafe() {
        let lib = include_str!("lib.rs");
        assert!(lib.contains("#![forbid(unsafe_code)]"));
    }

    #[test]
    fn crate_sources_contain_no_custom_unsafe() {
        let sources = [
            include_str!("contract.rs"),
            include_str!("redact.rs"),
            include_str!("wipe.rs"),
            include_str!("memory.rs"),
            include_str!("linux_secret_service.rs"),
            include_str!("windows_credential_manager.rs"),
            include_str!("macos_keychain.rs"),
            include_str!("os_store.rs"),
        ];
        for source in sources {
            assert!(!source.contains("unsafe {"));
            assert!(!source.contains("unsafe{"));
            assert!(!source.contains("unsafe fn"));
            assert!(!source.contains("unsafe impl"));
            assert!(!source.contains("unsafe trait"));
        }
    }

    #[test]
    fn crate_does_not_list_zeroize() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("zeroize"));
    }

    #[test]
    fn publish_is_false() {
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("publish.workspace = true"));
        let workspace = include_str!("../../Cargo.toml");
        assert!(workspace.contains("publish = false"));
    }
}
