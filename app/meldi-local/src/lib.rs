// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Sync local model client.
//! The host must be `127.0.0.1` or `::1`.
//! `new` does not open a socket.
//! TLS 1.3 uses rustls. The only key exchange is X25519MLKEM768.
//! The only cipher suite is TLS13_AES_256_GCM_SHA384.
//! This crate does not name a weight file.
//! The trust adapter signs with Ed25519 and ML-DSA-65. The model client does not sign.

mod answer;
mod listen;
mod tls;
mod trust;

pub use answer::read_answer_text;

pub use listen::{health_is_pq, request_health, ListenError, LoopbackListener};

pub use trust::{AwsLcSigner, AwsLcVerifier, TrustParts, TrustPaths};

use std::sync::Arc;
use std::time::Duration;

use rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768;
use rustls::crypto::CryptoProvider;

pub use meldi_core::{
    ClientError, LocalAnswer, LocalKind, LocalModelPort, LocalTarget, LoopDepth, LoopDepthStatus,
};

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

    /// Sets the request budget. The default is 2 seconds.
    /// The budget must be above zero and at most 60 seconds.
    /// `new` does not open a socket.
    pub fn with_timeout(timeout: Duration) -> Result<Self, ClientError> {
        if timeout.is_zero() || timeout > Duration::from_secs(60) {
            return Err(ClientError::TimeoutBound);
        }
        Ok(Self::build(DEFAULT_BODY_LIMIT, timeout, Vec::new()))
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
                .map_err(|_| ClientError::TlsRootsInvalid)?;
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
        if target.loop_depth.is_some() && !self.supports_per_request_loop_depth(target.kind) {
            return Err(ClientError::LoopDepthUnsupported);
        }
        if !host_is_loopback(target.base) {
            return Err(ClientError::HostBlocked);
        }
        if target.base.starts_with("https://") && !self.has_tls_roots {
            return Err(ClientError::TlsRootsMissing);
        }
        match self.once(target, target.model, target.loop_depth) {
            Ok(text) => Ok(LocalAnswer {
                text,
                used_fallback: false,
                loop_depth_status: depth_status(target.loop_depth),
            }),
            Err(ClientError::Unreachable) => {
                let Some(fallback) = target.fallback_model else {
                    return Err(ClientError::Unreachable);
                };
                let text = self.once(target, fallback, None)?;
                Ok(LocalAnswer {
                    text,
                    used_fallback: true,
                    loop_depth_status: LoopDepthStatus::RuntimeDefault,
                })
            }
            Err(err) => Err(err),
        }
    }

    fn once(
        &self,
        target: &LocalTarget<'_>,
        model: &str,
        loop_depth: Option<LoopDepth>,
    ) -> Result<String, ClientError> {
        if loop_depth.is_some() {
            return Err(ClientError::LoopDepthUnsupported);
        }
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

impl LocalModelPort for LocalClient {
    fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
        LocalClient::complete(self, target)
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

pub(crate) fn local_provider() -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![TLS13_AES_256_GCM_SHA384],
        kx_groups: vec![X25519MLKEM768],
        ..default_provider()
    }
}

pub(crate) fn host_is_loopback(url: &str) -> bool {
    if url.contains('\\') || url.contains('@') || url.contains('?') || url.contains('#') {
        return false;
    }
    let Ok(uri) = ureq::http::Uri::try_from(url) else {
        return false;
    };
    if uri.query().is_some() {
        return false;
    }
    match uri.scheme_str() {
        Some("http") | Some("https") => {}
        _ => return false,
    }
    if uri.port_u16().is_none() {
        return false;
    }
    matches!(uri.host(), Some("127.0.0.1") | Some("::1") | Some("[::1]"))
}

fn depth_status(loop_depth: Option<LoopDepth>) -> LoopDepthStatus {
    match loop_depth {
        Some(depth) => LoopDepthStatus::Applied(depth),
        None => LoopDepthStatus::RuntimeDefault,
    }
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
    use super::{
        host_is_loopback, ClientError, LocalClient, LocalKind, LocalModelPort, LocalTarget,
    };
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
    fn the_client_is_the_model_port() {
        fn assert_port<T: LocalModelPort>(_: &T) {}
        assert_port(&LocalClient::new());
    }

    #[test]
    fn the_provider_offers_only_x25519mlkem768_and_tls_1_3() {
        let client = LocalClient::new();
        let provider = client.provider();
        assert_eq!(provider.kx_groups.len(), 1);
        assert_eq!(provider.kx_groups[0].name(), NamedGroup::X25519MLKEM768);
        assert_eq!(provider.cipher_suites.len(), 1);
        assert_eq!(
            provider.cipher_suites[0].suite(),
            CipherSuite::TLS13_AES_256_GCM_SHA384
        );
        assert!(provider.cipher_suites[0].tls13().is_some());
    }

    #[test]
    fn loopback_urls_use_http_uri_and_a_numeric_port() {
        assert!(host_is_loopback("http://127.0.0.1:9/api/generate"));
        assert!(host_is_loopback("https://[::1]:9/v1/chat/completions"));
        assert!(!host_is_loopback("https://[::1]/v1/chat/completions"));
        assert!(!host_is_loopback("http://127.0.0.1:abc/"));
        assert!(!host_is_loopback("http://127.0.0.1:9/api?x=1"));
        assert!(!host_is_loopback("http://127.0.0.1:9/api#frag"));
        assert!(!host_is_loopback("http://127.0.0.1:9/a\\b"));
        assert!(!host_is_loopback("http://localhost:9/"));
        assert!(!host_is_loopback("http://user@127.0.0.1:9/"));
    }

    #[test]
    fn a_bad_pem_is_not_a_missing_root() {
        match LocalClient::new().with_tls_roots([b"not-a-certificate".as_slice()]) {
            Err(ClientError::TlsRootsInvalid) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
        match LocalClient::new().with_tls_roots(std::iter::empty::<Vec<u8>>()) {
            Err(ClientError::TlsRootsMissing) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn with_timeout_stays_inside_sixty_seconds() {
        assert!(LocalClient::with_timeout(std::time::Duration::from_millis(200)).is_ok());
        assert!(LocalClient::with_timeout(std::time::Duration::from_secs(2)).is_ok());
        assert!(LocalClient::with_timeout(std::time::Duration::from_secs(60)).is_ok());
        match LocalClient::with_timeout(std::time::Duration::ZERO) {
            Err(ClientError::TimeoutBound) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
        match LocalClient::with_timeout(std::time::Duration::from_secs(61)) {
            Err(ClientError::TimeoutBound) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn crates_forbid_unsafe_code() {
        let files = [
            include_str!("lib.rs"),
            include_str!("../../meldi-core/src/lib.rs"),
            include_str!("../../meldi-store/src/lib.rs"),
            include_str!("../../meldi-shell/src/main.rs"),
            include_str!("../../meldi-ui/src/main.rs"),
        ];
        for source in files {
            let found = source.lines().any(|line| {
                let code = line.split("//").next().unwrap_or("");
                code.contains("#![forbid(unsafe_code)]")
            });
            assert!(found);
        }
    }

    #[test]
    fn ureq_requires_at_least_3_6_0() {
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains(">=3.6.0, <4"));
    }

    #[test]
    fn the_design_records_classical_cert_checks() {
        let design = include_str!("../../../docs/changes/local-model-clients/design.md");
        assert!(design.contains(
            "rustls TLS certificate signature verification stays classical (ECDSA, RSA, or Ed25519)"
        ));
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
        assert!(host_is_loopback("https://[::1]:9/v1/chat/completions"));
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
                loop_depth: None,
                prompt: "hi",
            })
            .expect_err("blocked");
        assert_eq!(err, ClientError::HostBlocked);
        assert_eq!(err.to_string(), "the host is not loopback");
        assert!(!err.to_string().contains("example"));
    }
}
