// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Hosted profile store stub. Wave 2-C fills this module.
//! The store may keep a key name. It must not keep a key value.
//! This module does not open a password store.

use meldi_core::hosted_profile::{HostedKind, HostedModelRef};
use meldi_core::keystore::KeyName;

/// True when the text is a frozen hosted kind.
pub fn hosted_kind_ok(kind: &str) -> bool {
    HostedKind::parse(kind).is_some()
}

/// True when the text is a frozen key name.
pub fn key_name_ok(name: &str) -> bool {
    KeyName::parse(name).is_ok()
}

/// Wave 0 stub. Wave 2-C writes the hosted model on the profile.
pub fn save_hosted_model(_model: &HostedModelRef) -> Result<(), &'static str> {
    Err("the hosted profile store is not filled")
}

#[cfg(test)]
mod tests {
    use super::{hosted_kind_ok, key_name_ok, save_hosted_model};
    use meldi_core::hosted_profile::{HostedKind, HostedModelRef};

    #[test]
    fn store_accepts_hosted_kinds_and_key_names_only() {
        assert!(hosted_kind_ok("openai"));
        assert!(hosted_kind_ok("anthropic"));
        assert!(!hosted_kind_ok("bedrock"));
        assert!(!hosted_kind_ok("ollama"));
        assert!(key_name_ok("openai/home"));
        assert!(!key_name_ok("openai"));
    }

    #[test]
    fn the_stub_does_not_write_a_hosted_model() {
        let model =
            HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "openai/home").expect("model");
        assert!(save_hosted_model(&model).is_err());
    }
}
