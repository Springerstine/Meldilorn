// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Windows Credential Manager backend. Wave 2-A fills this module.
//! If a Credential Manager crate needs `unsafe`, isolate that crate here.
//! Do not add custom `unsafe`.

use crate::contract::{KeyName, KeystoreError, SecretBytes};

pub const BACKEND_NAME: &str = "credential-manager";

pub fn put(_name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
    Err(KeystoreError::Stub)
}

pub fn get(_name: &KeyName) -> Result<SecretBytes, KeystoreError> {
    Err(KeystoreError::Stub)
}

pub fn delete(_name: &KeyName) -> Result<(), KeystoreError> {
    Err(KeystoreError::Stub)
}
