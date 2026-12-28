// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Hosted model panel stub. Wave 2-C fills this module.
//! The later merge mounts this module.
//! This stub asks for no API key.

/// Permission text for a hosted row. The page stores the key name only.
pub const HOSTED_KEY_NAME_ONLY: &str = "The page stores the key name only.";

#[cfg(test)]
mod tests {
    use super::HOSTED_KEY_NAME_ONLY;

    #[test]
    fn the_stub_names_the_key_name_rule() {
        assert!(HOSTED_KEY_NAME_ONLY.contains("key name only"));
    }
}
