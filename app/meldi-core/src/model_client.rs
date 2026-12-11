// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sync local model client.
//! The host must be `127.0.0.1` or `::1`.
//! `new` does not open a socket.
//! TLS 1.3 uses rustls. The only key exchange is X25519MLKEM768.
//! This module does not sign. It does not name a weight file.

use std::sync::Arc;
use std::time::Duration;

use rustls::crypto::aws_lc_rs::cipher_suite::{
    TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256,
};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768;
use rustls::crypto::CryptoProvider;

/// Ollama or llama.cpp. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Ollama,
    LlamaCpp,
}

/// One local call. `fallback_model` is set only when the profile names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTarget<'a> {
    pub base: &'a str,
    pub kind: LocalKind,
    pub model: &'a str,
    pub fallback_model: Option<&'a str>,
    pub prompt: &'a str,
}

/// The text from the local server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAnswer {
    pub text: String,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError {
    HostBlocked,
    Unreachable,
    TlsFailed,
    BodyTooLarge,
    BodyLimit,
    TlsRootsMissing,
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
        }
    }
}

/// Default response cap. 16 MiB.
const DEFAULT_BODY_LIMIT: u64 = 16 * 1024 * 1024;

/// One sync client. The TLS provider is fixed at construction.
pub struct LocalClient {
    agent: ureq::Agent,
    #[cfg(test)]
    provider: Arc<CryptoProvider>,
    body_limit: u64,
    timeout: Duration,
    has_tls_roots: bool,
}

impl LocalClient {
    pub fn new() -> Self {
        Self::build(DEFAULT_BODY_LIMIT, Duration::from_secs(2), Vec::new())
    }

    /// The cap is an upper bound. A value above 16 MiB is rejected. A smaller value is kept.
    pub fn with_body_limit(limit: u64) -> Result<Self, ClientError> {
        if limit > DEFAULT_BODY_LIMIT {
            return Err(ClientError::BodyLimit);
        }
        Ok(Self::build(limit, Duration::from_secs(2), Vec::new()))
    }

    /// Sets the request budget. The default is 2 seconds. `new` does not open a socket.
    pub fn with_timeout(timeout: Duration) -> Self {
        Self::build(DEFAULT_BODY_LIMIT, timeout, Vec::new())
    }

    /// Trusts these PEM certificates for a local TLS model server.
    /// The caller supplies the roots. This slice does not ship a root store.
    pub fn with_tls_roots<I, B>(self, certs: I) -> Result<Self, ClientError>
    where
        I: IntoIterator<Item = B>,
        B: AsRef<[u8]>,
    {
        let mut roots = Vec::new();
        for pem in certs {
            let cert = ureq::tls::Certificate::from_pem(pem.as_ref())
                .map_err(|_| ClientError::TlsRootsMissing)?;
            roots.push(cert);
        }
        if roots.is_empty() {
            return Err(ClientError::TlsRootsMissing);
        }
        Ok(Self::build(self.body_limit, self.timeout, roots))
    }

    fn build(
        body_limit: u64,
        timeout: Duration,
        roots: Vec<ureq::tls::Certificate<'static>>,
    ) -> Self {
        let has_tls_roots = !roots.is_empty();
        let provider = Arc::new(local_provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::Specific(Arc::new(roots)))
            .unversioned_rustls_crypto_provider(Arc::clone(&provider))
            .build();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .max_redirects(0)
            .proxy(None)
            .tls_config(tls)
            .build()
            .new_agent();
        Self {
            agent,
            #[cfg(test)]
            provider,
            body_limit,
            timeout,
            has_tls_roots,
        }
    }

    #[cfg(test)]
    pub(crate) fn provider(&self) -> &CryptoProvider {
        &self.provider
    }

    pub fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
        if !host_is_loopback(target.base) {
            return Err(ClientError::HostBlocked);
        }
        if target.base.starts_with("https://") && !self.has_tls_roots {
            return Err(ClientError::TlsRootsMissing);
        }
        match self.once(target, target.model) {
            Ok(text) => Ok(LocalAnswer {
                text,
                used_fallback: false,
            }),
            Err(ClientError::Unreachable) => {
                let Some(fallback) = target.fallback_model else {
                    return Err(ClientError::Unreachable);
                };
                let text = self.once(target, fallback)?;
                Ok(LocalAnswer {
                    text,
                    used_fallback: true,
                })
            }
            Err(err) => Err(err),
        }
    }

    fn once(&self, target: &LocalTarget<'_>, model: &str) -> Result<String, ClientError> {
        let url = endpoint(target.base, target.kind);
        let body = request_body(target.kind, model, target.prompt);
        match self.agent.post(&url).send(body) {
            Ok(mut response) => {
                let status = response.status().as_u16();
                if status != 200 {
                    return Err(ClientError::Unreachable);
                }
                let https = target.base.starts_with("https://");
                response
                    .body_mut()
                    .with_config()
                    .limit(self.body_limit)
                    .read_to_string()
                    .map_err(|err| map_error(err, https))
            }
            Err(err) => Err(map_error(err, target.base.starts_with("https://"))),
        }
    }
}

impl Default for LocalClient {
    fn default() -> Self {
        Self::new()
    }
}

fn map_error(err: ureq::Error, https: bool) -> ClientError {
    match err {
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::Pem(_) => {
            ClientError::TlsFailed
        }
        ureq::Error::Io(err) if https && err.kind() == std::io::ErrorKind::InvalidData => {
            ClientError::TlsFailed
        }
        ureq::Error::BodyExceedsLimit(_) => ClientError::BodyTooLarge,
        _ => ClientError::Unreachable,
    }
}

fn local_provider() -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256],
        kx_groups: vec![X25519MLKEM768],
        ..default_provider()
    }
}

pub(crate) fn host_is_loopback(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    let hostport = rest.split('/').next().unwrap_or("");
    if hostport.is_empty() || hostport.contains('@') {
        return false;
    }
    let host = if let Some(inner) = hostport.strip_prefix('[') {
        let Some((host, _)) = inner.split_once(']') else {
            return false;
        };
        host
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    host == "127.0.0.1" || host == "::1"
}

fn endpoint(base: &str, kind: LocalKind) -> String {
    let base = base.trim_end_matches('/');
    match kind {
        LocalKind::Ollama => format!("{base}/api/generate"),
        LocalKind::LlamaCpp => format!("{base}/v1/chat/completions"),
    }
}

fn request_body(kind: LocalKind, model: &str, prompt: &str) -> String {
    let model = json_string(model);
    let prompt = json_string(prompt);
    match kind {
        LocalKind::Ollama => {
            format!(r#"{{"model":{model},"prompt":{prompt},"stream":false}}"#)
        }
        LocalKind::LlamaCpp => {
            format!(r#"{{"model":{model},"messages":[{{"role":"user","content":{prompt}}}]}}"#)
        }
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::{host_is_loopback, ClientError, LocalClient, LocalKind, LocalTarget};
    use rustls::CipherSuite;
    use rustls::NamedGroup;

    #[test]
    fn https_transport_errors_keep_fallback_and_tls_apart() {
        assert_eq!(
            super::map_error(ureq::Error::StatusCode(503), true),
            ClientError::Unreachable
        );
        assert_eq!(
            super::map_error(ureq::Error::StatusCode(302), true),
            ClientError::Unreachable
        );
        assert_eq!(
            super::map_error(ureq::Error::Timeout(ureq::Timeout::Connect), true),
            ClientError::Unreachable
        );
        assert_eq!(
            super::map_error(
                ureq::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::ConnectionRefused,
                    "closed"
                )),
                true
            ),
            ClientError::Unreachable
        );
        assert_eq!(
            super::map_error(ureq::Error::Tls("handshake"), true),
            ClientError::TlsFailed
        );
        assert_eq!(
            super::map_error(
                ureq::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "corrupt"
                )),
                true
            ),
            ClientError::TlsFailed
        );
    }

    #[test]
    fn the_provider_offers_only_x25519mlkem768_and_tls_1_3() {
        let client = LocalClient::new();
        let provider = client.provider();
        assert_eq!(provider.kx_groups.len(), 1);
        assert_eq!(provider.kx_groups[0].name(), NamedGroup::X25519MLKEM768);
        assert_eq!(provider.cipher_suites.len(), 2);
        let suites: Vec<CipherSuite> = provider
            .cipher_suites
            .iter()
            .map(|suite| suite.suite())
            .collect();
        assert!(suites.contains(&CipherSuite::TLS13_AES_256_GCM_SHA384));
        assert!(suites.contains(&CipherSuite::TLS13_CHACHA20_POLY1305_SHA256));
        assert!(provider
            .cipher_suites
            .iter()
            .all(|suite| suite.tls13().is_some()));
    }

    #[test]
    fn with_body_limit_rejects_a_cap_above_16_mib() {
        assert!(LocalClient::with_body_limit(4).is_ok());
        assert!(LocalClient::with_body_limit(16 * 1024 * 1024).is_ok());
        match LocalClient::with_body_limit(16 * 1024 * 1024 + 1) {
            Err(ClientError::BodyLimit) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn only_loopback_hosts_are_allowed() {
        assert!(host_is_loopback("http://127.0.0.1:9/api/generate"));
        assert!(host_is_loopback("https://[::1]/v1/chat/completions"));
        assert!(!host_is_loopback("http://localhost/"));
        assert!(!host_is_loopback("http://example.com/"));
        assert!(!host_is_loopback("http://8.8.8.8/"));
        assert!(!host_is_loopback("http://user@127.0.0.1/"));
        let client = LocalClient::new();
        let err = client
            .complete(&LocalTarget {
                base: "http://example.com",
                kind: LocalKind::Ollama,
                model: "primary",
                fallback_model: Some("fallback"),
                prompt: "hi",
            })
            .expect_err("blocked");
        assert_eq!(err, ClientError::HostBlocked);
        assert_eq!(err.to_string(), "the host is not loopback");
        assert!(!err.to_string().contains("example"));
    }
}
