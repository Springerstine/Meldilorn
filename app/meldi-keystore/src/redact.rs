// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Redact a secret value. Logs and Debug output use this text.

use crate::contract::SecretBytes;

/// Return the redacted form. Never return the secret bytes.
pub fn redact_secret(_secret: &SecretBytes) -> &'static str {
    "<redacted>"
}
