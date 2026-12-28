// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted model kind and client port.
//! `LocalKind` stays `ollama` and `llama_cpp`.
//! Bedrock stays later. This module does not open a socket.
//! The later merge re-exports these items from `lib.rs`.
//! Wave 2-B fills the profile codec. Wave 2-C fills the client.

use crate::keystore::KeyName;
use crate::model::model_name_ok;

/// IANA name of the required key exchange. RFC 10024.
pub const REQUIRED_KX_GROUP: &str = "X25519MLKEM768";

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

/// One hosted call. Debug output redacts the model name and the prompt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HostedTarget<'a> {
    pub kind: HostedKind,
    pub model: &'a str,
    pub key_name: &'a str,
    pub prompt: &'a str,
}

/// The text from the hosted provider. Debug output redacts the text.
#[derive(Clone, PartialEq, Eq)]
pub struct HostedAnswer {
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostedClientError {
    OfflineOnly,
    MissingKey,
    TlsFailed,
    ClassicalFallback,
    Unreachable,
    BadAnswer,
    Stub,
}

/// The hosted model adapter implements this port.
pub trait HostedModelPort {
    fn complete(&self, target: &HostedTarget<'_>) -> Result<HostedAnswer, HostedClientError>;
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

impl std::fmt::Debug for HostedTarget<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostedTarget")
            .field("kind", &self.kind)
            .field("model", &"<redacted>")
            .field("key_name", &self.key_name)
            .field("prompt", &"<redacted>")
            .finish()
    }
}

impl std::fmt::Debug for HostedAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostedAnswer")
            .field("text", &"<redacted>")
            .finish()
    }
}

impl std::fmt::Display for HostedClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OfflineOnly => f.write_str("the profile is offline only"),
            Self::MissingKey => f.write_str("the key name is not in the store"),
            Self::TlsFailed => f.write_str("tls negotiation failed"),
            Self::ClassicalFallback => f.write_str("the provider does not offer X25519MLKEM768"),
            Self::Unreachable => f.write_str("the hosted model is unreachable"),
            Self::BadAnswer => f.write_str("the model answer is missing"),
            Self::Stub => f.write_str("the hosted client is not filled"),
        }
    }
}

/// WHILE a profile is offline only, refuse a hosted model call.
pub fn allow_hosted_call(offline_only: bool) -> Result<(), HostedClientError> {
    if offline_only {
        Err(HostedClientError::OfflineOnly)
    } else {
        Ok(())
    }
}

/// Fail closed unless the session is TLS 1.3 and the group is `X25519MLKEM768`.
/// There is no classical fallback.
pub fn require_hosted_tls(tls13: bool, group: Option<&str>) -> Result<(), HostedClientError> {
    if !tls13 {
        return Err(HostedClientError::TlsFailed);
    }
    match group {
        Some(REQUIRED_KX_GROUP) => Ok(()),
        Some(_) => Err(HostedClientError::ClassicalFallback),
        None => Err(HostedClientError::ClassicalFallback),
    }
}

/// Frozen profile JSON keys for a hosted model object.
pub const HOSTED_MODEL_KEYS: [&str; 3] = ["kind", "name", "key_name"];

/// Wave 0 stub. Wave 2-B writes this object on the profile.
pub fn hosted_model_value(_model: &HostedModelRef) -> Option<()> {
    None
}

/// Wave 0 stub client. Wave 2-C fills `meldi-local`.
pub struct StubHostedClient;

impl HostedModelPort for StubHostedClient {
    fn complete(&self, _target: &HostedTarget<'_>) -> Result<HostedAnswer, HostedClientError> {
        Err(HostedClientError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        allow_hosted_call, require_hosted_tls, HostedAnswer, HostedClientError, HostedKind,
        HostedModelPort, HostedModelRef, HostedTarget, StubHostedClient, HOSTED_MODEL_KEYS,
        REQUIRED_KX_GROUP,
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
    }

    #[test]
    fn offline_only_blocks_a_hosted_call() {
        assert_eq!(allow_hosted_call(true), Err(HostedClientError::OfflineOnly));
        assert_eq!(allow_hosted_call(false), Ok(()));
    }

    #[test]
    fn tls_check_fails_closed_without_the_pq_group() {
        assert_eq!(require_hosted_tls(true, Some(REQUIRED_KX_GROUP)), Ok(()));
        assert_eq!(
            require_hosted_tls(true, Some("X25519")),
            Err(HostedClientError::ClassicalFallback)
        );
        assert_eq!(
            require_hosted_tls(true, None),
            Err(HostedClientError::ClassicalFallback)
        );
        assert_eq!(
            require_hosted_tls(false, Some(REQUIRED_KX_GROUP)),
            Err(HostedClientError::TlsFailed)
        );
    }

    #[test]
    fn debug_redacts_the_prompt_and_the_model() {
        let target = HostedTarget {
            kind: HostedKind::OpenAi,
            model: "model-secret-xyz",
            key_name: "openai/home",
            prompt: "prompt-secret-xyz",
        };
        let shown = format!("{target:?}");
        assert!(!shown.contains("model-secret-xyz"));
        assert!(!shown.contains("prompt-secret-xyz"));
        assert!(shown.contains("openai/home"));
        let answer = HostedAnswer {
            text: "answer-secret-xyz".to_string(),
        };
        let shown = format!("{answer:?}");
        assert!(!shown.contains("answer-secret-xyz"));
    }

    #[test]
    fn the_stub_client_fails_closed() {
        let target = HostedTarget {
            kind: HostedKind::Anthropic,
            model: "claude-test",
            key_name: "anthropic/home",
            prompt: "hi",
        };
        assert_eq!(
            StubHostedClient.complete(&target),
            Err(HostedClientError::Stub)
        );
    }
}
