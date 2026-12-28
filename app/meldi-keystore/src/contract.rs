// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Frozen copies of the core port types.
//! The later merge switches these names to `meldi_core` re-exports.
//! Wave 0 keeps `lib.rs` wiring to module declarations only.

pub use meldi_core::keystore::{KeyName, KeystoreError, KeystorePort, SecretBytes};
