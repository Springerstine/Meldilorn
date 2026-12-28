// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Redact a secret value. Logs and Debug output use this text.

use crate::contract::SecretBytes;

/// Return the redacted form. Never return the secret bytes.
pub fn redact_secret(_secret: &SecretBytes) -> &'static str {
    "<redacted>"
}

#[cfg(test)]
mod tests {
    use super::redact_secret;
    use crate::contract::SecretBytes;

    #[test]
    fn redact_never_returns_the_bytes() {
        let bytes = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        let shown = redact_secret(&bytes);
        assert_eq!(shown, "<redacted>");
        assert!(!shown.contains("hidden-bytes-xyz"));
        let debug = format!("{bytes:?}");
        assert!(!debug.contains("hidden-bytes-xyz"));
        assert!(debug.contains("<redacted>"));
    }
}
