// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In-memory store for unit tests.
//! This store never talks to the OS password store.
//! Tests put dummy bytes only. They do not use a real secret.

use std::collections::BTreeMap;

use crate::contract::{KeyName, KeystoreError, KeystorePort, SecretBytes};
use crate::wipe::wipe_vec;

/// A fake store. Drop wipes every stored value.
#[derive(Default)]
pub struct MemoryKeystore {
    items: BTreeMap<String, Vec<u8>>,
}

impl MemoryKeystore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Drop for MemoryKeystore {
    fn drop(&mut self) {
        for value in self.items.values_mut() {
            wipe_vec(value);
        }
        self.items.clear();
    }
}

impl KeystorePort for MemoryKeystore {
    fn put(&mut self, name: &KeyName, secret: &SecretBytes) -> Result<(), KeystoreError> {
        if let Some(old) = self.items.get_mut(name.as_str()) {
            wipe_vec(old);
        }
        self.items
            .insert(name.as_str().to_string(), secret.as_bytes().to_vec());
        Ok(())
    }

    fn get(&self, name: &KeyName) -> Result<SecretBytes, KeystoreError> {
        match self.items.get(name.as_str()) {
            Some(bytes) => Ok(SecretBytes::new(bytes.clone())),
            None => Err(KeystoreError::Missing),
        }
    }

    fn delete(&mut self, name: &KeyName) -> Result<(), KeystoreError> {
        match self.items.remove(name.as_str()) {
            Some(mut bytes) => {
                wipe_vec(&mut bytes);
                Ok(())
            }
            None => Err(KeystoreError::Missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryKeystore;
    use crate::contract::{KeyName, KeystoreError, KeystorePort, SecretBytes};
    use crate::redact::redact_secret;

    fn dummy() -> SecretBytes {
        SecretBytes::new(b"hidden-bytes-xyz".to_vec())
    }

    #[test]
    fn memory_store_round_trip_uses_dummy_bytes() {
        let name = KeyName::parse("openai/home").expect("name");
        let mut store = MemoryKeystore::new();
        store.put(&name, &dummy()).expect("put");
        let got = store.get(&name).expect("get");
        assert_eq!(got.as_bytes(), b"hidden-bytes-xyz");
        let shown = format!("{got:?}");
        assert!(!shown.contains("hidden-bytes-xyz"));
        assert_eq!(redact_secret(&got), "<redacted>");
        store.delete(&name).expect("delete");
        assert_eq!(store.get(&name), Err(KeystoreError::Missing));
    }

    #[test]
    fn memory_store_replaces_and_wipes_the_old_value() {
        let name = KeyName::parse("anthropic/home").expect("name");
        let mut store = MemoryKeystore::new();
        store.put(&name, &dummy()).expect("put");
        let next = SecretBytes::new(b"other-dummy-bytes".to_vec());
        store.put(&name, &next).expect("replace");
        let got = store.get(&name).expect("get");
        assert_eq!(got.as_bytes(), b"other-dummy-bytes");
        let shown = format!("{got:?}");
        assert!(!shown.contains("other-dummy-bytes"));
        assert!(!shown.contains("hidden-bytes-xyz"));
    }

    #[test]
    fn missing_name_fails_closed() {
        let name = KeyName::parse("openai/home").expect("name");
        let mut store = MemoryKeystore::new();
        assert_eq!(store.get(&name), Err(KeystoreError::Missing));
        assert_eq!(store.delete(&name), Err(KeystoreError::Missing));
        let shown = format!("{}", KeystoreError::Missing);
        assert!(!shown.contains("hidden-bytes-xyz"));
    }
}
