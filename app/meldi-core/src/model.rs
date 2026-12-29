// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local model call. The adapter owns the HTTP client.
//! This module does not open a socket. It does not sign.

/// Ollama or llama.cpp. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Ollama,
    LlamaCpp,
}

impl LocalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::LlamaCpp => "llama_cpp",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "ollama" => Some(Self::Ollama),
            "llama_cpp" => Some(Self::LlamaCpp),
            _ => None,
        }
    }
}

/// One loop pass count. The bound is 1 to 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopDepth(u8);

impl LoopDepth {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 8;

    pub fn new(value: u8) -> Option<Self> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Some(Self(value))
        } else {
            None
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }

    /// Empty text is the runtime default. A whole number from 1 to 8 is a depth.
    /// Any other text is refused. This function does not clamp.
    pub fn parse_field(text: &str) -> Result<Option<Self>, &'static str> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let digits = text.bytes().all(|byte| byte.is_ascii_digit());
        let canonical = digits && !(text.len() > 1 && text.starts_with('0'));
        if !canonical {
            return Err(LOOP_FIELD_ERROR);
        }
        let Ok(value) = text.parse::<u8>() else {
            return Err(LOOP_FIELD_ERROR);
        };
        match Self::new(value) {
            Some(depth) => Ok(Some(depth)),
            None => Err(LOOP_FIELD_ERROR),
        }
    }
}

const LOOP_FIELD_ERROR: &str = "Enter a whole number from 1 to 8, or leave the field empty.";

/// The page shows this pair after a successful run.
pub fn encode_run_view(text: &str, status: &str) -> String {
    let mut out = String::from("{\"text\":");
    push_json_string(&mut out, text);
    out.push_str(",\"loop_depth_status\":");
    push_json_string(&mut out, status);
    out.push('}');
    out
}

/// Read the text and the status from `encode_run_view`.
pub fn decode_run_view(raw: &str) -> Option<(String, String)> {
    let rest = raw.strip_prefix("{\"text\":")?;
    let (text, rest) = read_json_string(rest)?;
    let rest = rest.strip_prefix(",\"loop_depth_status\":")?;
    let (status, rest) = read_json_string(rest)?;
    if rest == "}" {
        Some((text, status))
    } else {
        None
    }
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            control if control.is_control() => {}
            other => out.push(other),
        }
    }
    out.push('"');
}

fn read_json_string(raw: &str) -> Option<(String, &str)> {
    let raw = raw.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                let used = raw.len() - chars.as_str().len();
                return Some((out, &raw[used..]));
            }
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                _ => return None,
            },
            control if control.is_control() => return None,
            other => out.push(other),
        }
    }
    None
}

/// What the adapter did with the requested loop depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopDepthStatus {
    RuntimeDefault,
    Applied(LoopDepth),
}

/// A logical model name. The loopback URL is not stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRef {
    pub kind: LocalKind,
    pub name: String,
    pub loop_depth: Option<LoopDepth>,
}

impl ModelRef {
    pub fn new(kind: LocalKind, name: &str) -> Option<Self> {
        if !model_name_ok(name) {
            return None;
        }
        Some(Self {
            kind,
            name: name.to_string(),
            loop_depth: None,
        })
    }

    pub fn with_loop_depth(mut self, loop_depth: Option<LoopDepth>) -> Self {
        self.loop_depth = loop_depth;
        self
    }
}

/// ASCII name, 1 to 128 bytes. `..` is rejected.
pub fn model_name_ok(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 128
        && !name.contains("..")
        && bytes.iter().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'/' | b'-')
        })
}

/// One local call. `fallback_model` is set only when the profile names one.
/// Debug output redacts the model names and the prompt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LocalTarget<'a> {
    pub base: &'a str,
    pub kind: LocalKind,
    pub model: &'a str,
    pub fallback_model: Option<&'a str>,
    pub loop_depth: Option<LoopDepth>,
    pub prompt: &'a str,
}

impl std::fmt::Debug for LocalTarget<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalTarget")
            .field("base", &self.base)
            .field("kind", &self.kind)
            .field("model", &"<redacted>")
            .field("fallback_model", &self.fallback_model.map(|_| "<redacted>"))
            .field("loop_depth", &self.loop_depth)
            .field("prompt", &"<redacted>")
            .finish()
    }
}

/// The text from the local server. Debug output redacts the text.
#[derive(Clone, PartialEq, Eq)]
pub struct LocalAnswer {
    pub text: String,
    pub used_fallback: bool,
    pub loop_depth_status: LoopDepthStatus,
}

impl std::fmt::Debug for LocalAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalAnswer")
            .field("text", &"<redacted>")
            .field("used_fallback", &self.used_fallback)
            .field("loop_depth_status", &self.loop_depth_status)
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
    BadAnswer,
    TimeoutBound,
    LoopDepthUnsupported,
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
            ClientError::BadAnswer => f.write_str("the model answer is missing"),
            ClientError::TimeoutBound => f.write_str("the timeout is outside the 60 second budget"),
            ClientError::LoopDepthUnsupported => {
                f.write_str("the adapter does not support a per-request loop depth")
            }
        }
    }
}

/// The local model adapter implements this port.
pub trait LocalModelPort {
    /// `false` means a set loop depth fails closed before a request.
    fn supports_per_request_loop_depth(&self, _kind: LocalKind) -> bool {
        false
    }

    fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError>;
}

#[cfg(test)]
mod tests {
    use super::{
        ClientError, LocalAnswer, LocalKind, LocalModelPort, LocalTarget, LoopDepth,
        LoopDepthStatus,
    };

    #[test]
    fn debug_redacts_the_prompt_and_the_model() {
        let target = LocalTarget {
            base: "http://127.0.0.1:9",
            kind: LocalKind::Ollama,
            model: "model-secret-xyz",
            fallback_model: Some("fallback-secret-xyz"),
            loop_depth: None,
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
            loop_depth_status: LoopDepthStatus::RuntimeDefault,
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
        assert!(!cargo.contains("meldi-sandbox"));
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

    #[test]
    fn loop_depth_accepts_one_through_eight() {
        assert!(LoopDepth::new(0).is_none());
        assert_eq!(LoopDepth::new(1).map(LoopDepth::get), Some(1));
        assert_eq!(LoopDepth::new(8).map(LoopDepth::get), Some(8));
        assert!(LoopDepth::new(9).is_none());
        assert_eq!(LoopDepth::MIN, 1);
        assert_eq!(LoopDepth::MAX, 8);
        assert_eq!(LoopDepth::parse_field("").unwrap(), None);
        assert_eq!(LoopDepth::parse_field("   ").unwrap(), None);
        assert_eq!(LoopDepth::parse_field("1").unwrap().unwrap().get(), 1);
        assert_eq!(LoopDepth::parse_field("8").unwrap().unwrap().get(), 8);
        assert!(LoopDepth::parse_field("0").is_err());
        assert!(LoopDepth::parse_field("9").is_err());
        assert!(LoopDepth::parse_field("4.0").is_err());
        assert!(LoopDepth::parse_field("04").is_err());
        assert!(LoopDepth::parse_field("no").is_err());
        let view = super::encode_run_view("say \"hi\"", "runtime-default");
        assert_eq!(
            super::decode_run_view(&view).unwrap(),
            ("say \"hi\"".to_string(), "runtime-default".to_string())
        );
    }

    struct DepthAdapter;

    impl LocalModelPort for DepthAdapter {
        fn supports_per_request_loop_depth(&self, _kind: LocalKind) -> bool {
            true
        }

        fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
            let depth = target.loop_depth.expect("depth");
            Ok(LocalAnswer {
                text: "applied".to_string(),
                used_fallback: false,
                loop_depth_status: LoopDepthStatus::Applied(depth),
            })
        }
    }

    #[test]
    fn a_supporting_adapter_reports_the_applied_depth() {
        let depth = LoopDepth::new(4).expect("depth");
        let answer = DepthAdapter
            .complete(&LocalTarget {
                base: "http://127.0.0.1:9",
                kind: LocalKind::LlamaCpp,
                model: "local",
                fallback_model: Some("other"),
                loop_depth: Some(depth),
                prompt: "hi",
            })
            .expect("applied");
        assert_eq!(answer.loop_depth_status, LoopDepthStatus::Applied(depth));
        assert!(DepthAdapter.supports_per_request_loop_depth(LocalKind::Ollama));
    }
}
