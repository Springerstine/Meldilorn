// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! macOS Keychain backend. Wave 2-A fills this module.
//! If a Keychain crate needs `unsafe`, isolate that crate here.
//! Do not add custom `unsafe`.

use crate::contract::{KeyName, KeystoreError, SecretBytes};

pub const BACKEND_NAME: &str = "keychain";

pub fn put(_name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
    Err(KeystoreError::Stub)
}

pub fn get(_name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    Err(KeystoreError::Stub)
}

pub fn delete(_name: &KeyName) -> Result<(), KeystoreError> {
    Err(KeystoreError::Stub)
}
