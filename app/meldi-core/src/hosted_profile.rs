// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted model kind on a profile.
//! `LocalKind` stays `ollama` and `llama_cpp`.
//! Bedrock stays later. This module does not open a socket.
//! The profile stores the key name. It does not store the key.
//! Wave 2-C fills the codec and the store. The later merge re-exports these items.

use crate::keystore::KeyName;
use crate::model::model_name_ok;

/// Hosted kinds for the first slice. Bedrock is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostedKind {
    OpenAi,
    Anthropic,
}

/// One hosted model on a profile. The key name is stored. The key is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedModelRef {
    pub kind: HostedKind,
    pub name: String,
    pub key_name: KeyName,
}

impl HostedKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "openai" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            _ => None,
        }
    }
}

impl HostedModelRef {
    pub fn new(kind: HostedKind, name: &str, key_name: &str) -> Option<Self> {
        if !model_name_ok(name) {
            return None;
        }
        let key_name = KeyName::parse(key_name).ok()?;
        if key_name.provider() != kind.as_str() {
            return None;
        }
        Some(Self {
            kind,
            name: name.to_string(),
            key_name,
        })
    }
}

/// Frozen profile JSON keys for a hosted model object.
pub const HOSTED_MODEL_KEYS: [&str; 3] = ["kind", "name", "key_name"];

/// Wave 0 stub. Wave 2-C writes this object on the profile.
pub fn hosted_model_value(_model: &HostedModelRef) -> Option<()> {
    None
}

#[cfg(test)]
mod tests {
    use super::{HostedKind, HostedModelRef, HOSTED_MODEL_KEYS};
    use crate::model::LocalKind;

    #[test]
    fn local_kind_stays_the_two_local_names() {
        assert_eq!(LocalKind::Ollama.as_str(), "ollama");
        assert_eq!(LocalKind::LlamaCpp.as_str(), "llama_cpp");
        assert!(LocalKind::parse("openai").is_none());
        assert!(HostedKind::parse("openai").is_some());
        assert!(HostedKind::parse("anthropic").is_some());
        assert!(HostedKind::parse("bedrock").is_none());
        assert!(HostedKind::parse("ollama").is_none());
    }

    #[test]
    fn hosted_model_stores_the_key_name_only() {
        let model =
            HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "openai/home").expect("model");
        assert_eq!(model.key_name.as_str(), "openai/home");
        assert!(HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "anthropic/home").is_none());
        assert_eq!(HOSTED_MODEL_KEYS, ["kind", "name", "key_name"]);
    }
}
