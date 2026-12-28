// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Key-store port. The core sees names and a port.
//! The OS password store lives in `meldi-keystore`.
//! This module does not open a store. It does not hold a secret value.
//! The later merge re-exports these items from `lib.rs`.
//! `SecretBytes` wipes its bytes on drop. Debug never prints those bytes.

/// First-slice providers. Bedrock stays later.
pub const HOSTED_PROVIDERS: [&str; 2] = ["openai", "anthropic"];

/// A key name. The form is `provider/profile`, such as `openai/home`.
/// This type holds names only. It does not hold a secret value.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyName(String);

/// A secret value that Debug never prints.
/// Drop and `zeroize` overwrite the bytes. The later merge keeps this type off logs and profile files.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes(Vec<u8>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeystoreError {
    BadName,
    Missing,
    Denied,
    Backend,
    UnsupportedOs,
    Stub,
}

/// The OS password-store adapter implements this port.
/// The core crate does not depend on `meldi-keystore`.
pub trait KeystorePort {
    fn put(&mut self, name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError>;
    fn get(&self, name: &KeyName) -> Result<SecretBytes, KeystoreError>;
    fn delete(&mut self, name: &KeyName) -> Result<(), KeystoreError>;
}

impl KeyName {
    /// Accept `openai/home` or `anthropic/home`. Refuse any other provider.
    pub fn parse(text: &str) -> Result<Self, KeystoreError> {
        let Some((provider, profile)) = text.split_once('/') else {
            return Err(KeystoreError::BadName);
        };
        if profile.contains('/') {
            return Err(KeystoreError::BadName);
        }
        if !HOSTED_PROVIDERS.contains(&provider) {
            return Err(KeystoreError::BadName);
        }
        if !profile_part_ok(profile) {
            return Err(KeystoreError::BadName);
        }
        Ok(Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn provider(&self) -> &str {
        self.0
            .split_once('/')
            .map(|(provider, _)| provider)
            .unwrap_or("")
    }

    pub fn profile(&self) -> &str {
        self.0
            .split_once('/')
            .map(|(_, profile)| profile)
            .unwrap_or("")
    }
}

impl std::fmt::Debug for KeyName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("KeyName").field(&self.0).finish()
    }
}

impl SecretBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Overwrite the secret bytes with zeros. Keep the length.
    pub fn zeroize(&mut self) {
        wipe_bytes(&mut self.0);
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl std::fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretBytes(<redacted>)")
    }
}

impl std::fmt::Display for KeystoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadName => f.write_str("the key name is not allowed"),
            Self::Missing => f.write_str("the key name is not in the store"),
            Self::Denied => f.write_str("the password store refused the call"),
            Self::Backend => f.write_str("the password store failed"),
            Self::UnsupportedOs => {
                f.write_str("this operating system has no password-store backend")
            }
            Self::Stub => f.write_str("the password-store backend is not filled"),
        }
    }
}

fn wipe_bytes(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

fn profile_part_ok(profile: &str) -> bool {
    let bytes = profile.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && !profile.starts_with('.')
        && !profile.contains('\\')
        && !profile.contains(':')
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Wave 0 stub. Wave 2-A fills a fake for tests in `meldi-keystore`.
pub struct StubKeystore;

impl KeystorePort for StubKeystore {
    fn put(&mut self, _name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
        Err(KeystoreError::Stub)
    }

    fn get(&self, _name: &KeyName) -> Result<SecretBytes, KeystoreError> {
        Err(KeystoreError::Stub)
    }

    fn delete(&mut self, _name: &KeyName) -> Result<(), KeystoreError> {
        Err(KeystoreError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyName, KeystoreError, KeystorePort, SecretBytes, StubKeystore};

    #[test]
    fn key_name_accepts_provider_and_profile() {
        let name = KeyName::parse("openai/home").expect("name");
        assert_eq!(name.as_str(), "openai/home");
        assert_eq!(name.provider(), "openai");
        assert_eq!(name.profile(), "home");
        assert!(KeyName::parse("anthropic/home").is_ok());
    }

    #[test]
    fn key_name_refuses_bedrock_and_a_secret_value() {
        assert_eq!(KeyName::parse("bedrock/home"), Err(KeystoreError::BadName));
        assert_eq!(KeyName::parse("openai"), Err(KeystoreError::BadName));
        assert_eq!(
            KeyName::parse("openai/home/extra"),
            Err(KeystoreError::BadName)
        );
        assert_eq!(KeyName::parse("openai/"), Err(KeystoreError::BadName));
        assert_eq!(KeyName::parse("not-a-name"), Err(KeystoreError::BadName));
    }

    #[test]
    fn debug_redacts_the_secret_bytes() {
        let bytes = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        let shown = format!("{bytes:?}");
        assert!(!shown.contains("hidden-bytes-xyz"));
        assert!(shown.contains("<redacted>"));
    }

    #[test]
    fn zeroize_overwrites_the_secret_bytes() {
        let mut bytes = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        bytes.zeroize();
        assert!(bytes.as_bytes().iter().all(|byte| *byte == 0));
        assert_eq!(bytes.as_bytes().len(), b"hidden-bytes-xyz".len());
        let shown = format!("{bytes:?}");
        assert!(!shown.contains("hidden-bytes-xyz"));
        assert!(shown.contains("<redacted>"));
    }

    #[test]
    fn the_stub_port_fails_closed() {
        let name = KeyName::parse("openai/home").expect("name");
        let bytes = SecretBytes::new(b"x".to_vec());
        let mut store = StubKeystore;
        assert_eq!(store.put(&name, &bytes), Err(KeystoreError::Stub));
        assert_eq!(store.get(&name), Err(KeystoreError::Stub));
        assert_eq!(store.delete(&name), Err(KeystoreError::Stub));
    }

    #[test]
    fn core_does_not_depend_on_the_keystore_crate() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("meldi-keystore"));
    }

    #[test]
    fn error_display_holds_no_secret_bytes() {
        let shown = format!("{}", KeystoreError::Backend);
        assert!(!shown.contains("hidden-bytes-xyz"));
        assert_eq!(shown, "the password store failed");
    }
}
