// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local model call. The adapter owns the HTTP client.
//! This module does not open a socket. It does not sign.

/// Ollama or llama.cpp. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Ollama,
    LlamaCpp,
}

/// One local call. `fallback_model` is set only when the profile names one.
/// Debug output redacts the model names and the prompt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LocalTarget<'a> {
    pub base: &'a str,
    pub kind: LocalKind,
    pub model: &'a str,
    pub fallback_model: Option<&'a str>,
    pub prompt: &'a str,
}

impl std::fmt::Debug for LocalTarget<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalTarget")
            .field("base", &self.base)
            .field("kind", &self.kind)
            .field("model", &"<redacted>")
            .field("fallback_model", &self.fallback_model.map(|_| "<redacted>"))
            .field("prompt", &"<redacted>")
            .finish()
    }
}

/// The text from the local server. Debug output redacts the text.
#[derive(Clone, PartialEq, Eq)]
pub struct LocalAnswer {
    pub text: String,
    pub used_fallback: bool,
}

impl std::fmt::Debug for LocalAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalAnswer")
            .field("text", &"<redacted>")
            .field("used_fallback", &self.used_fallback)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError {
    HostBlocked,
    Unreachable,
    TlsFailed,
    BodyTooLarge,
    BodyLimit,
    TlsRootsMissing,
    TlsRootsInvalid,
    TimeoutBound,
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::HostBlocked => f.write_str("the host is not loopback"),
            ClientError::Unreachable => f.write_str("the model is unreachable"),
            ClientError::TlsFailed => f.write_str("tls negotiation failed"),
            ClientError::BodyTooLarge => f.write_str("the response is too large"),
            ClientError::BodyLimit => f.write_str("the body cap is above 16 MiB"),
            ClientError::TlsRootsMissing => f.write_str("tls roots are not configured"),
            ClientError::TlsRootsInvalid => f.write_str("the tls root is not a certificate"),
            ClientError::TimeoutBound => f.write_str("the timeout is outside the 2 second budget"),
        }
    }
}

/// The local model adapter implements this port.
pub trait LocalModelPort {
    fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError>;
}

#[cfg(test)]
mod tests {
    use super::{LocalAnswer, LocalKind, LocalTarget};

    #[test]
    fn debug_redacts_the_prompt_and_the_model() {
        let target = LocalTarget {
            base: "http://127.0.0.1:9",
            kind: LocalKind::Ollama,
            model: "model-secret-xyz",
            fallback_model: Some("fallback-secret-xyz"),
            prompt: "prompt-secret-xyz",
        };
        let shown = format!("{target:?}");
        assert!(!shown.contains("model-secret-xyz"));
        assert!(!shown.contains("fallback-secret-xyz"));
        assert!(!shown.contains("prompt-secret-xyz"));
        assert!(shown.contains("<redacted>"));
        let answer = LocalAnswer {
            text: "answer-secret-xyz".to_string(),
            used_fallback: false,
        };
        let shown = format!("{answer:?}");
        assert!(!shown.contains("answer-secret-xyz"));
        assert!(shown.contains("<redacted>"));
    }

    #[test]
    fn core_does_not_depend_on_the_adapters() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("ureq"));
        assert!(!cargo.contains("rusqlite"));
        assert!(!cargo.contains("rustls"));
    }

    #[test]
    fn the_core_does_not_export_host_file_helpers() {
        let lib = include_str!("lib.rs");
        assert!(!lib.contains("pub mod owner_fs"));
        assert!(!lib.contains("load_owner_id"));
        assert!(!lib.contains("ensure_dir"));
        let memory = include_str!("memory/mod.rs");
        assert!(!memory.contains("fn stored_row_count"));
        assert!(!memory.contains("fn file_contains"));
    }
}
