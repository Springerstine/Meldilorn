// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted model kind on a profile.
//! `LocalKind` stays `ollama` and `llama_cpp`.
//! Bedrock stays later. This module does not open a socket.
//! The profile stores the key name. It does not store the key.
//! Wave 2-C writes the codec and the store. The later merge re-exports these items.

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

/// The three stored fields. The key value is absent.
pub fn hosted_model_value(model: &HostedModelRef) -> [(&'static str, String); 3] {
    [
        (HOSTED_MODEL_KEYS[0], model.kind.as_str().to_string()),
        (HOSTED_MODEL_KEYS[1], model.name.clone()),
        (HOSTED_MODEL_KEYS[2], model.key_name.as_str().to_string()),
    ]
}

/// WHILE a profile is offline only, a hosted model is not ready for a call.
pub fn hosted_ready(offline_only: bool, hosted: Option<&HostedModelRef>) -> bool {
    hosted.is_some() && !offline_only
}

/// Parse one hosted kind, name, and key name. Bedrock is refused.
pub fn parse_hosted_model(kind: &str, name: &str, key_name: &str) -> Option<HostedModelRef> {
    let kind = HostedKind::parse(kind)?;
    HostedModelRef::new(kind, name, key_name)
}

#[cfg(test)]
mod tests {
    use super::{
        hosted_model_value, hosted_ready, parse_hosted_model, HostedKind, HostedModelRef,
        HOSTED_MODEL_KEYS,
    };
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
        let fields = hosted_model_value(&model);
        assert_eq!(fields[0], ("kind", "openai".to_string()));
        assert_eq!(fields[1], ("name", "gpt-test".to_string()));
        assert_eq!(fields[2], ("key_name", "openai/home".to_string()));
        let shown = format!("{fields:?}");
        assert!(shown.contains("openai/home"));
        assert!(!shown.contains("secret"));
    }

    #[test]
    fn parse_refuses_bedrock_and_a_mismatched_key_name() {
        assert!(parse_hosted_model("openai", "gpt-test", "openai/home").is_some());
        assert!(parse_hosted_model("anthropic", "claude-test", "anthropic/home").is_some());
        assert!(parse_hosted_model("bedrock", "bedrock-test", "openai/home").is_none());
        assert!(parse_hosted_model("openai", "gpt-test", "anthropic/home").is_none());
        assert!(parse_hosted_model("openai", "gpt-test", "openai").is_none());
    }

    #[test]
    fn offline_only_is_not_ready_for_a_hosted_call() {
        let model =
            HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "openai/home").expect("model");
        assert!(hosted_ready(false, Some(&model)));
        assert!(!hosted_ready(true, Some(&model)));
        assert!(!hosted_ready(false, None));
    }
}
