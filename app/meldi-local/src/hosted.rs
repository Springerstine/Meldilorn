// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted model client for OpenAI and Anthropic.
//! TLS 1.3 only. The only accepted group is X25519MLKEM768.
//! A missing group fails closed. There is no classical fallback.
//! `offline_only` refuses the call before a socket opens.
//! The profile and the logs hold the key name. They do not hold the key.
//! Bedrock stays later.
//! OpenAI: POST https://api.openai.com/v1/chat/completions
//! https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create/
//! Anthropic: POST https://api.anthropic.com/v1/messages
//! https://platform.claude.com/docs/en/api/messages/create

use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use meldi_core::hosted::{
    allow_hosted_call, require_hosted_tls, HostedAnswer, HostedClientError, HostedModelPort,
    HostedTarget, REQUIRED_KX_GROUP,
};
use meldi_core::hosted_profile::HostedKind;
use meldi_core::keystore::{KeyName, KeystoreError, KeystorePort, SecretBytes};
use meldi_core::llama_assistant_text;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::local_provider;

/// Default HTTPS port for the hosted providers.
const HOSTED_PORT: u16 = 443;
/// Cap one hosted answer body at 16 MiB.
const BODY_LIMIT: usize = 16 * 1024 * 1024;
/// Connect and read timeout.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Anthropic Messages API version header.
/// Source: https://platform.claude.com/docs/en/api/versioning
const ANTHROPIC_VERSION: &str = "2026-10-21";
/// Anthropic requires `max_tokens`. Source: the Messages API create page.
const ANTHROPIC_MAX_TOKENS: u32 = 1024;

/// Linux PEM roots. This client reads only these three files.
/// Windows and macOS load the OS trust store through `native_roots`.
/// If no roots load, TLS fails closed.
const CA_BUNDLES: &[&str] = &[
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/cert.pem",
];
/// Cap one HTTP header block.
const HEADER_LIMIT: usize = 8192;

/// One hosted HTTP reply. Debug redacts the body.
#[derive(Clone, PartialEq, Eq)]
pub struct HostedHttpReply {
    pub status: u16,
    pub body: String,
    pub tls13: bool,
    pub group: Option<String>,
}

impl fmt::Debug for HostedHttpReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedHttpReply")
            .field("status", &self.status)
            .field("body", &"<redacted>")
            .field("tls13", &self.tls13)
            .field("group", &self.group)
            .finish()
    }
}

/// The hosted adapter posts JSON after the TLS check.
pub trait HostedTransport {
    fn post_json(
        &self,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(String, String)],
        auth: HostedAuth<'_>,
        body: &str,
    ) -> Result<HostedHttpReply, HostedClientError>;
}

/// Auth header source. The key bytes stay in `SecretBytes`.
#[derive(Clone, Copy)]
pub enum HostedAuth<'a> {
    Bearer(&'a SecretBytes),
    ApiKey(&'a SecretBytes),
}

/// Live HTTPS transport. It offers TLS 1.3 and `X25519MLKEM768` only.
pub struct LiveHostedTransport {
    roots: RootCertStore,
}

impl LiveHostedTransport {
    pub fn new() -> Result<Self, HostedClientError> {
        Ok(Self {
            roots: load_system_roots()?,
        })
    }

    pub fn with_pem_roots<I, B>(certs: I) -> Result<Self, HostedClientError>
    where
        I: IntoIterator<Item = B>,
        B: AsRef<[u8]>,
    {
        let mut roots = RootCertStore::empty();
        for pem in certs {
            let mut added = 0usize;
            for cert in CertificateDer::pem_slice_iter(pem.as_ref()) {
                let cert = cert.map_err(|_| HostedClientError::TlsFailed)?;
                roots.add(cert).map_err(|_| HostedClientError::TlsFailed)?;
                added += 1;
            }
            if added == 0 {
                return Err(HostedClientError::TlsFailed);
            }
        }
        if roots.is_empty() {
            return Err(HostedClientError::TlsFailed);
        }
        Ok(Self { roots })
    }
}

impl HostedTransport for LiveHostedTransport {
    fn post_json(
        &self,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(String, String)],
        auth: HostedAuth<'_>,
        body: &str,
    ) -> Result<HostedHttpReply, HostedClientError> {
        live_post(&self.roots, host, port, path, headers, auth, body)
    }
}

/// Hosted client. It reads a key by name. It does not store the key.
pub struct HostedClient {
    offline_only: bool,
    store: Option<Box<dyn KeystorePort>>,
    transport: Box<dyn HostedTransport>,
    port: u16,
    host_override: Option<String>,
}

impl fmt::Debug for HostedClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedClient")
            .field("offline_only", &self.offline_only)
            .field("has_store", &self.store.is_some())
            .field("port", &self.port)
            .finish()
    }
}

impl HostedClient {
    /// Build a live client. `new` does not open a socket.
    /// A missing password store makes `complete` return `MissingKey`.
    pub fn new() -> Self {
        let transport = LiveHostedTransport::new()
            .map(|live| Box::new(live) as Box<dyn HostedTransport>)
            .unwrap_or_else(|_| Box::new(ClosedTransport));
        Self {
            offline_only: false,
            store: None,
            transport,
            port: HOSTED_PORT,
            host_override: None,
        }
    }

    pub fn with_store(mut self, store: Box<dyn KeystorePort>) -> Self {
        self.store = Some(store);
        self
    }

    pub fn with_offline_only(mut self, offline_only: bool) -> Self {
        self.offline_only = offline_only;
        self
    }

    pub fn with_transport(mut self, transport: Box<dyn HostedTransport>) -> Self {
        self.transport = transport;
        self
    }

    /// Test hook. Production calls keep port 443 and the provider host.
    #[cfg(test)]
    pub fn with_endpoint(mut self, host: &str, port: u16) -> Self {
        self.host_override = Some(host.to_string());
        self.port = port;
        self
    }

    /// Check offline-only, then the TLS group, then run `complete`.
    pub fn complete_checked(
        &self,
        offline_only: bool,
        tls13: bool,
        group: Option<&str>,
        target: &HostedTarget<'_>,
    ) -> Result<HostedAnswer, HostedClientError> {
        allow_hosted_call(offline_only)?;
        require_hosted_tls(tls13, group)?;
        self.complete(target)
    }

    fn host_for(&self, kind: HostedKind) -> &str {
        if let Some(host) = self.host_override.as_deref() {
            return host;
        }
        match kind {
            HostedKind::OpenAi => "api.openai.com",
            HostedKind::Anthropic => "api.anthropic.com",
        }
    }
}

impl Default for HostedClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HostedModelPort for HostedClient {
    fn complete(&self, target: &HostedTarget<'_>) -> Result<HostedAnswer, HostedClientError> {
        allow_hosted_call(self.offline_only)?;
        let held = load_key_bytes(self.store.as_deref(), target)?;
        let (path, headers, body, auth) = build_request(target, &held)?;
        let host = self.host_for(target.kind);
        let reply = self
            .transport
            .post_json(host, self.port, path, &headers, auth, &body)?;
        require_hosted_tls(reply.tls13, reply.group.as_deref())?;
        if reply.status != 200 {
            return Err(HostedClientError::Unreachable);
        }
        let text = read_answer(target.kind, &reply.body)?;
        Ok(HostedAnswer { text })
    }
}

struct ClosedTransport;

impl HostedTransport for ClosedTransport {
    fn post_json(
        &self,
        _host: &str,
        _port: u16,
        _path: &str,
        _headers: &[(String, String)],
        _auth: HostedAuth<'_>,
        _body: &str,
    ) -> Result<HostedHttpReply, HostedClientError> {
        Err(HostedClientError::TlsFailed)
    }
}

fn load_key_bytes(
    store: Option<&dyn KeystorePort>,
    target: &HostedTarget<'_>,
) -> Result<SecretBytes, HostedClientError> {
    let Some(store) = store else {
        return Err(HostedClientError::MissingKey);
    };
    let name = KeyName::parse(target.key_name).map_err(|_| HostedClientError::MissingKey)?;
    if name.provider() != target.kind.as_str() {
        return Err(HostedClientError::MissingKey);
    }
    store.get(&name).map_err(map_store_error)
}

fn map_store_error(_err: KeystoreError) -> HostedClientError {
    HostedClientError::MissingKey
}

type HostedRequest<'a> = (&'static str, Vec<(String, String)>, String, HostedAuth<'a>);

fn header_bytes_ok(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(|byte| !byte.is_ascii_control())
}

fn build_request<'a>(
    target: &HostedTarget<'_>,
    held: &'a SecretBytes,
) -> Result<HostedRequest<'a>, HostedClientError> {
    if std::str::from_utf8(held.as_bytes()).is_err() || !header_bytes_ok(held.as_bytes()) {
        return Err(HostedClientError::MissingKey);
    }
    let model = json_string(target.model);
    let prompt = json_string(target.prompt);
    match target.kind {
        HostedKind::OpenAi => {
            let body =
                format!(r#"{{"model":{model},"messages":[{{"role":"user","content":{prompt}}}]}}"#);
            let headers = vec![("Content-Type".to_string(), "application/json".to_string())];
            Ok((
                "/v1/chat/completions",
                headers,
                body,
                HostedAuth::Bearer(held),
            ))
        }
        HostedKind::Anthropic => {
            let body = format!(
                r#"{{"model":{model},"max_tokens":{ANTHROPIC_MAX_TOKENS},"messages":[{{"role":"user","content":{prompt}}}]}}"#
            );
            let headers = vec![
                (
                    "anthropic-version".to_string(),
                    ANTHROPIC_VERSION.to_string(),
                ),
                ("Content-Type".to_string(), "application/json".to_string()),
            ];
            Ok(("/v1/messages", headers, body, HostedAuth::ApiKey(held)))
        }
    }
}

/// Request bytes that wipe on drop and on every explicit wipe.
struct WipeBuf {
    bytes: Vec<u8>,
}

impl WipeBuf {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    fn extend(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    fn push_str(&mut self, text: &str) {
        self.extend(text.as_bytes());
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn wipe(&mut self) {
        self.bytes.fill(0);
        std::hint::black_box(&self.bytes);
    }
}

impl Drop for WipeBuf {
    fn drop(&mut self) {
        self.wipe();
    }
}

fn read_answer(kind: HostedKind, body: &str) -> Result<String, HostedClientError> {
    match kind {
        HostedKind::OpenAi => llama_assistant_text(body).ok_or(HostedClientError::BadAnswer),
        HostedKind::Anthropic => anthropic_text(body).ok_or(HostedClientError::BadAnswer),
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Load hosted TLS roots.
/// Linux reads the three PEM bundle paths only.
/// Windows and macOS load the OS trust store through `native_roots`.
/// A host with no roots cannot open a hosted TLS session.
fn load_system_roots() -> Result<RootCertStore, HostedClientError> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        return crate::native_roots::load_native_roots();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    for path in CA_BUNDLES {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let mut roots = RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(&bytes) {
            let Ok(cert) = cert else {
                continue;
            };
            let _ = roots.add(cert);
        }
        if !roots.is_empty() {
            return Ok(roots);
        }
    }
    Err(HostedClientError::TlsFailed)
}

fn live_post(
    roots: &RootCertStore,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(String, String)],
    auth: HostedAuth<'_>,
    body: &str,
) -> Result<HostedHttpReply, HostedClientError> {
    let mut config = ClientConfig::builder_with_provider(Arc::new(local_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| HostedClientError::TlsFailed)?
        .with_root_certificates(roots.clone())
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let server_name =
        ServerName::try_from(host.to_string()).map_err(|_| HostedClientError::TlsFailed)?;
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|_| HostedClientError::Unreachable)?
        .next()
        .ok_or(HostedClientError::Unreachable)?;
    let mut sock =
        TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|_| HostedClientError::Unreachable)?;
    sock.set_read_timeout(Some(TIMEOUT))
        .map_err(|_| HostedClientError::Unreachable)?;
    sock.set_write_timeout(Some(TIMEOUT))
        .map_err(|_| HostedClientError::Unreachable)?;
    let mut conn = ClientConnection::new(Arc::new(config), server_name)
        .map_err(|_| HostedClientError::TlsFailed)?;
    conn.complete_io(&mut sock).map_err(map_io_tls)?;
    while conn.is_handshaking() {
        conn.complete_io(&mut sock).map_err(map_io_tls)?;
    }
    let tls13 = conn.protocol_version() == Some(rustls::ProtocolVersion::TLSv1_3);
    let group = conn
        .negotiated_key_exchange_group()
        .map(|item| group_label(item.name()).to_string());
    require_hosted_tls(tls13, group.as_deref())?;
    let mut request = http_request(host, path, headers, auth, body);
    let mut tls = StreamOwned::new(conn, sock);
    let wrote = tls
        .write_all(request.as_bytes())
        .and_then(|()| tls.flush())
        .map_err(|_| HostedClientError::Unreachable);
    request.wipe();
    wrote?;
    let raw = read_http_body(&mut tls)?;
    Ok(HostedHttpReply {
        status: raw.0,
        body: raw.1,
        tls13,
        group,
    })
}

fn map_io_tls(err: std::io::Error) -> HostedClientError {
    if let Some(rustls_err) = err
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
    {
        return map_rustls_error(rustls_err);
    }
    if err.kind() == std::io::ErrorKind::InvalidData {
        return HostedClientError::TlsFailed;
    }
    if err.kind() == std::io::ErrorKind::UnexpectedEof
        || err.kind() == std::io::ErrorKind::ConnectionReset
        || err.kind() == std::io::ErrorKind::ConnectionAborted
    {
        return HostedClientError::ClassicalFallback;
    }
    HostedClientError::Unreachable
}

fn map_rustls_error(err: &rustls::Error) -> HostedClientError {
    match err {
        rustls::Error::InvalidCertificate(_) | rustls::Error::NoCertificatesPresented => {
            HostedClientError::TlsFailed
        }
        rustls::Error::PeerIncompatible(_)
        | rustls::Error::AlertReceived(_)
        | rustls::Error::PeerMisbehaved(_)
        | rustls::Error::InappropriateMessage { .. }
        | rustls::Error::InappropriateHandshakeMessage { .. } => {
            HostedClientError::ClassicalFallback
        }
        _ => HostedClientError::TlsFailed,
    }
}

fn group_label(group: rustls::NamedGroup) -> &'static str {
    match group {
        rustls::NamedGroup::X25519MLKEM768 => REQUIRED_KX_GROUP,
        rustls::NamedGroup::X25519 => "X25519",
        _ => "other",
    }
}

fn http_request(
    host: &str,
    path: &str,
    headers: &[(String, String)],
    auth: HostedAuth<'_>,
    body: &str,
) -> WipeBuf {
    let mut out = WipeBuf::new();
    out.push_str("POST ");
    out.push_str(path);
    out.push_str(" HTTP/1.1\r\nHost: ");
    out.push_str(host);
    out.push_str("\r\nConnection: close\r\nContent-Length: ");
    out.push_str(&body.len().to_string());
    out.push_str("\r\n");
    match auth {
        HostedAuth::Bearer(secret) => {
            out.push_str("Authorization: Bearer ");
            out.extend(secret.as_bytes());
            out.push_str("\r\n");
        }
        HostedAuth::ApiKey(secret) => {
            out.push_str("x-api-key: ");
            out.extend(secret.as_bytes());
            out.push_str("\r\n");
        }
    }
    for (name, value) in headers {
        out.push_str(name);
        out.push_str(": ");
        out.push_str(value);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    out.push_str(body);
    out
}

fn read_http_body<R: Read>(io: &mut R) -> Result<(u16, String), HostedClientError> {
    let mut buf = Vec::new();
    let split = read_until_headers(io, &mut buf)?;
    let header = std::str::from_utf8(&buf[..split]).map_err(|_| HostedClientError::BadAnswer)?;
    let status = parse_status(header)?;
    let body_start = split.checked_add(4).ok_or(HostedClientError::BadAnswer)?;
    if transfer_chunked(header) {
        let body = read_chunked_body(io, &mut buf, body_start)?;
        return Ok((status, body));
    }
    if let Some(len) = content_length(header)? {
        if len > BODY_LIMIT {
            return Err(HostedClientError::BadAnswer);
        }
        let end = body_start
            .checked_add(len)
            .ok_or(HostedClientError::BadAnswer)?;
        read_exact_buf(io, &mut buf, end)?;
        let body = std::str::from_utf8(
            buf.get(body_start..end)
                .ok_or(HostedClientError::BadAnswer)?,
        )
        .map_err(|_| HostedClientError::BadAnswer)?
        .to_string();
        return Ok((status, body));
    }
    read_until_close(io, &mut buf)?;
    let body_bytes = buf.get(body_start..).ok_or(HostedClientError::BadAnswer)?;
    if body_bytes.len() > BODY_LIMIT {
        return Err(HostedClientError::BadAnswer);
    }
    let body = std::str::from_utf8(body_bytes)
        .map_err(|_| HostedClientError::BadAnswer)?
        .to_string();
    Ok((status, body))
}

fn read_until_headers<R: Read>(io: &mut R, buf: &mut Vec<u8>) -> Result<usize, HostedClientError> {
    let mut tmp = [0u8; 4096];
    loop {
        if let Some(split) = find_header_end(buf) {
            if split > HEADER_LIMIT {
                return Err(HostedClientError::BadAnswer);
            }
            return Ok(split);
        }
        if buf.len() > HEADER_LIMIT {
            return Err(HostedClientError::BadAnswer);
        }
        let n = io
            .read(&mut tmp)
            .map_err(|_| HostedClientError::Unreachable)?;
        if n == 0 {
            return Err(HostedClientError::BadAnswer);
        }
        let next = buf
            .len()
            .checked_add(n)
            .ok_or(HostedClientError::BadAnswer)?;
        if next > HEADER_LIMIT + 4 {
            return Err(HostedClientError::BadAnswer);
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

fn read_exact_buf<R: Read>(
    io: &mut R,
    buf: &mut Vec<u8>,
    end: usize,
) -> Result<(), HostedClientError> {
    let mut tmp = [0u8; 4096];
    while buf.len() < end {
        let n = io
            .read(&mut tmp)
            .map_err(|_| HostedClientError::Unreachable)?;
        if n == 0 {
            return Err(HostedClientError::BadAnswer);
        }
        let next = buf
            .len()
            .checked_add(n)
            .ok_or(HostedClientError::BadAnswer)?;
        buf.extend_from_slice(&tmp[..n]);
        if next > end.saturating_add(HEADER_LIMIT) {
            return Err(HostedClientError::BadAnswer);
        }
    }
    Ok(())
}

fn read_until_close<R: Read>(io: &mut R, buf: &mut Vec<u8>) -> Result<(), HostedClientError> {
    let mut tmp = [0u8; 4096];
    loop {
        let n = io
            .read(&mut tmp)
            .map_err(|_| HostedClientError::Unreachable)?;
        if n == 0 {
            return Ok(());
        }
        let next = buf
            .len()
            .checked_add(n)
            .ok_or(HostedClientError::BadAnswer)?;
        if next > HEADER_LIMIT + BODY_LIMIT + 4 {
            return Err(HostedClientError::BadAnswer);
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

fn read_chunked_body<R: Read>(
    io: &mut R,
    buf: &mut Vec<u8>,
    mut cursor: usize,
) -> Result<String, HostedClientError> {
    let mut decoded = Vec::new();
    loop {
        let line_end = loop {
            if let Some(rel) = find_crlf(buf.get(cursor..).unwrap_or(&[])) {
                break cursor
                    .checked_add(rel)
                    .ok_or(HostedClientError::BadAnswer)?;
            }
            read_more(io, buf)?;
            if buf.len() > HEADER_LIMIT + BODY_LIMIT + HEADER_LIMIT {
                return Err(HostedClientError::BadAnswer);
            }
        };
        let line = std::str::from_utf8(
            buf.get(cursor..line_end)
                .ok_or(HostedClientError::BadAnswer)?,
        )
        .map_err(|_| HostedClientError::BadAnswer)?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size =
            usize::from_str_radix(size_text, 16).map_err(|_| HostedClientError::BadAnswer)?;
        cursor = line_end
            .checked_add(2)
            .ok_or(HostedClientError::BadAnswer)?;
        if size == 0 {
            break;
        }
        if size > BODY_LIMIT {
            return Err(HostedClientError::BadAnswer);
        }
        let next_len = decoded
            .len()
            .checked_add(size)
            .ok_or(HostedClientError::BadAnswer)?;
        if next_len > BODY_LIMIT {
            return Err(HostedClientError::BadAnswer);
        }
        let data_end = cursor
            .checked_add(size)
            .ok_or(HostedClientError::BadAnswer)?;
        let chunk_end = data_end
            .checked_add(2)
            .ok_or(HostedClientError::BadAnswer)?;
        read_exact_buf(io, buf, chunk_end)?;
        if buf.get(data_end..chunk_end) != Some(b"\r\n") {
            return Err(HostedClientError::BadAnswer);
        }
        decoded.extend_from_slice(
            buf.get(cursor..data_end)
                .ok_or(HostedClientError::BadAnswer)?,
        );
        cursor = chunk_end;
    }
    String::from_utf8(decoded).map_err(|_| HostedClientError::BadAnswer)
}

fn read_more<R: Read>(io: &mut R, buf: &mut Vec<u8>) -> Result<(), HostedClientError> {
    let mut tmp = [0u8; 4096];
    let n = io
        .read(&mut tmp)
        .map_err(|_| HostedClientError::Unreachable)?;
    if n == 0 {
        return Err(HostedClientError::BadAnswer);
    }
    buf.extend_from_slice(&tmp[..n]);
    Ok(())
}

fn find_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(2).position(|window| window == b"\r\n")
}

fn transfer_chunked(header: &str) -> bool {
    for line in header.lines().skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("transfer-encoding")
            && value
                .split(',')
                .any(|part| part.trim().eq_ignore_ascii_case("chunked"))
        {
            return true;
        }
    }
    false
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_status(header: &str) -> Result<u16, HostedClientError> {
    let line = header.lines().next().ok_or(HostedClientError::BadAnswer)?;
    let mut parts = line.split_whitespace();
    let version = parts.next().ok_or(HostedClientError::BadAnswer)?;
    let code = parts.next().ok_or(HostedClientError::BadAnswer)?;
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(HostedClientError::BadAnswer);
    }
    code.parse().map_err(|_| HostedClientError::BadAnswer)
}

fn content_length(header: &str) -> Result<Option<usize>, HostedClientError> {
    for line in header.lines().skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("content-length") {
            let len = value
                .trim()
                .parse()
                .map_err(|_| HostedClientError::BadAnswer)?;
            return Ok(Some(len));
        }
    }
    Ok(None)
}

fn anthropic_text(body: &str) -> Option<String> {
    let value = parse_json(body).ok()?;
    let Json::Object(fields) = value else {
        return None;
    };
    let content = object_value(&fields, "content")?;
    match content {
        Json::String(text) if !text.is_empty() => Some(text.clone()),
        Json::Array(items) => {
            for item in items {
                let Json::Object(block) = item else {
                    continue;
                };
                let kind = object_value(block, "type").and_then(Json::as_str);
                if kind == Some("text") || kind.is_none() {
                    if let Some(text) = object_value(block, "text").and_then(Json::as_str) {
                        if !text.is_empty() {
                            return Some(text.to_string());
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

#[derive(Clone)]
enum Json {
    Null,
    Bool,
    Number,
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }
}

fn object_value<'a>(fields: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, item)| item)
}

const MAX_JSON_DEPTH: usize = 32;

fn parse_json(text: &str) -> Result<Json, ()> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        index: 0,
        depth: 0,
    };
    let value = parser.value()?;
    parser.skip();
    if parser.index != parser.bytes.len() {
        return Err(());
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    index: usize,
    depth: usize,
}

impl Parser<'_> {
    fn value(&mut self) -> Result<Json, ()> {
        self.skip();
        let byte = self.peek().ok_or(())?;
        match byte {
            b'n' => self.literal(b"null").map(|_| Json::Null),
            b't' => self.literal(b"true").map(|_| Json::Bool),
            b'f' => self.literal(b"false").map(|_| Json::Bool),
            b'"' => Ok(Json::String(self.string()?)),
            b'[' => self.array(),
            b'{' => self.object(),
            b'-' | b'0'..=b'9' => {
                self.number()?;
                Ok(Json::Number)
            }
            _ => Err(()),
        }
    }

    fn array(&mut self) -> Result<Json, ()> {
        self.enter()?;
        self.index += 1;
        let mut items = Vec::new();
        self.skip();
        if self.peek() == Some(b']') {
            self.index += 1;
            self.depth -= 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip();
            match self.peek() {
                Some(b',') => self.index += 1,
                Some(b']') => {
                    self.index += 1;
                    self.depth -= 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(()),
            }
        }
    }

    fn object(&mut self) -> Result<Json, ()> {
        self.enter()?;
        self.index += 1;
        let mut fields = Vec::new();
        self.skip();
        if self.peek() == Some(b'}') {
            self.index += 1;
            self.depth -= 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip();
            if self.peek() != Some(b'"') {
                return Err(());
            }
            let key = self.string()?;
            self.skip();
            if self.peek() != Some(b':') {
                return Err(());
            }
            self.index += 1;
            let value = self.value()?;
            fields.push((key, value));
            self.skip();
            match self.peek() {
                Some(b',') => self.index += 1,
                Some(b'}') => {
                    self.index += 1;
                    self.depth -= 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(()),
            }
        }
    }

    fn string(&mut self) -> Result<String, ()> {
        self.index += 1;
        let mut out = String::new();
        loop {
            let byte = self.bump().ok_or(())?;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.bump().ok_or(())?;
                    match esc {
                        b'"' | b'\\' | b'/' => out.push(esc as char),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self.take(4).ok_or(())?;
                            let text = std::str::from_utf8(hex).map_err(|_| ())?;
                            let code = u16::from_str_radix(text, 16).map_err(|_| ())?;
                            out.push(char::from_u32(u32::from(code)).ok_or(())?);
                        }
                        _ => return Err(()),
                    }
                }
                b if b < 0x20 => return Err(()),
                b if b < 0x80 => out.push(b as char),
                _ => {
                    self.index -= 1;
                    let rest = std::str::from_utf8(&self.bytes[self.index..]).map_err(|_| ())?;
                    let ch = rest.chars().next().ok_or(())?;
                    out.push(ch);
                    self.index += ch.len_utf8();
                }
            }
        }
    }

    fn number(&mut self) -> Result<(), ()> {
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        let start = self.index;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.index += 1;
        }
        if self.index == start {
            return Err(());
        }
        if self.peek() == Some(b'.') {
            self.index += 1;
            let frac = self.index;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
            if self.index == frac {
                return Err(());
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.index += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }
            let exp = self.index;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
            if self.index == exp {
                return Err(());
            }
        }
        Ok(())
    }

    fn literal(&mut self, text: &[u8]) -> Result<(), ()> {
        if self.bytes.get(self.index..self.index + text.len()) == Some(text) {
            self.index += text.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn enter(&mut self) -> Result<(), ()> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(());
        }
        self.depth += 1;
        Ok(())
    }

    fn skip(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.index += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.index += 1;
        Some(byte)
    }

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let slice = self.bytes.get(self.index..self.index + n)?;
        self.index += n;
        Some(slice)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_request, http_request, read_http_body, HostedAuth, HostedClient, HostedHttpReply,
        HostedTransport,
    };
    use meldi_core::hosted::{HostedClientError, HostedModelPort, HostedTarget, REQUIRED_KX_GROUP};
    use meldi_core::hosted_profile::HostedKind;
    use meldi_core::keystore::{KeyName, KeystoreError, KeystorePort, SecretBytes};
    use std::io::Cursor;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn target() -> HostedTarget<'static> {
        HostedTarget {
            kind: HostedKind::OpenAi,
            model: "gpt-test",
            key_name: "openai/home",
            prompt: "hi",
        }
    }

    struct MapStore {
        name: String,
        held: Vec<u8>,
    }

    impl KeystorePort for MapStore {
        fn put(&mut self, _name: &KeyName, _secret: &SecretBytes) -> Result<(), KeystoreError> {
            Err(KeystoreError::Denied)
        }

        fn get(&self, name: &KeyName) -> Result<SecretBytes, KeystoreError> {
            if name.as_str() == self.name {
                Ok(SecretBytes::new(self.held.clone()))
            } else {
                Err(KeystoreError::Missing)
            }
        }

        fn delete(&mut self, _name: &KeyName) -> Result<(), KeystoreError> {
            Err(KeystoreError::Denied)
        }
    }

    struct MockTransport {
        tls13: bool,
        group: Option<String>,
        status: u16,
        body: String,
        calls: Arc<AtomicUsize>,
        last_path: Mutex<String>,
        last_host: Mutex<String>,
        saw_auth_header: Mutex<bool>,
    }

    impl MockTransport {
        fn ok(body: &str) -> Self {
            Self {
                tls13: true,
                group: Some(REQUIRED_KX_GROUP.to_string()),
                status: 200,
                body: body.to_string(),
                calls: Arc::new(AtomicUsize::new(0)),
                last_path: Mutex::new(String::new()),
                last_host: Mutex::new(String::new()),
                saw_auth_header: Mutex::new(false),
            }
        }
    }

    impl HostedTransport for MockTransport {
        fn post_json(
            &self,
            host: &str,
            _port: u16,
            path: &str,
            headers: &[(String, String)],
            auth: super::HostedAuth<'_>,
            _body: &str,
        ) -> Result<HostedHttpReply, HostedClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self.last_path.lock().expect("path") = path.to_string();
            *self.last_host.lock().expect("host") = host.to_string();
            let _ = headers;
            let saw = match auth {
                super::HostedAuth::Bearer(secret) | super::HostedAuth::ApiKey(secret) => {
                    !secret.as_bytes().is_empty()
                }
            };
            *self.saw_auth_header.lock().expect("auth") = saw;
            Ok(HostedHttpReply {
                status: self.status,
                body: self.body.clone(),
                tls13: self.tls13,
                group: self.group.clone(),
            })
        }
    }

    struct SharedMock(Arc<MockTransport>);

    impl HostedTransport for SharedMock {
        fn post_json(
            &self,
            host: &str,
            port: u16,
            path: &str,
            headers: &[(String, String)],
            auth: super::HostedAuth<'_>,
            body: &str,
        ) -> Result<HostedHttpReply, HostedClientError> {
            self.0.post_json(host, port, path, headers, auth, body)
        }
    }

    fn client_with(store_name: &str, mock: Arc<MockTransport>) -> HostedClient {
        HostedClient::new()
            .with_store(Box::new(MapStore {
                name: store_name.to_string(),
                held: b"hidden-bytes-xyz".to_vec(),
            }))
            .with_transport(Box::new(SharedMock(mock)))
    }

    #[test]
    fn offline_only_refuses_before_tls() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(true, true, Some(REQUIRED_KX_GROUP), &target()),
            Err(HostedClientError::OfflineOnly)
        );
        let mock = Arc::new(MockTransport::ok(
            r#"{"choices":[{"message":{"content":"ok"}}]}"#,
        ));
        let calls = Arc::clone(&mock.calls);
        let client = client_with("openai/home", mock).with_offline_only(true);
        assert_eq!(
            client.complete(&target()),
            Err(HostedClientError::OfflineOnly)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_classical_group_fails_closed() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(false, true, Some("X25519"), &target()),
            Err(HostedClientError::ClassicalFallback)
        );
        assert_eq!(
            client.complete_checked(false, true, None, &target()),
            Err(HostedClientError::ClassicalFallback)
        );
        let mut mock = MockTransport::ok(r#"{"choices":[{"message":{"content":"ok"}}]}"#);
        mock.group = Some("X25519".to_string());
        let mock = Arc::new(mock);
        let client = client_with("openai/home", mock);
        assert_eq!(
            client.complete(&target()),
            Err(HostedClientError::ClassicalFallback)
        );
    }

    #[test]
    fn tls_1_2_fails_closed() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(false, false, Some(REQUIRED_KX_GROUP), &target()),
            Err(HostedClientError::TlsFailed)
        );
        let mut mock = MockTransport::ok(r#"{"choices":[{"message":{"content":"ok"}}]}"#);
        mock.tls13 = false;
        let client = client_with("openai/home", Arc::new(mock));
        assert_eq!(
            client.complete(&target()),
            Err(HostedClientError::TlsFailed)
        );
    }

    #[test]
    fn a_missing_key_does_not_open_the_transport() {
        let mock = Arc::new(MockTransport::ok(
            r#"{"choices":[{"message":{"content":"ok"}}]}"#,
        ));
        let calls = Arc::clone(&mock.calls);
        let client = HostedClient::new().with_transport(Box::new(SharedMock(mock)));
        assert_eq!(
            client.complete(&target()),
            Err(HostedClientError::MissingKey)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn openai_and_anthropic_complete_through_the_mock() {
        let openai = Arc::new(MockTransport::ok(
            r#"{"choices":[{"message":{"content":"openai-ok"}}]}"#,
        ));
        let client = client_with("openai/home", Arc::clone(&openai));
        let answer = client.complete(&target()).expect("openai");
        assert_eq!(answer.text, "openai-ok");
        assert_eq!(*openai.last_host.lock().expect("host"), "api.openai.com");
        assert_eq!(
            *openai.last_path.lock().expect("path"),
            "/v1/chat/completions"
        );
        assert!(*openai.saw_auth_header.lock().expect("auth"));
        let shown = format!("{client:?}");
        assert!(!shown.contains("hidden-bytes-xyz"));
        let shown = format!("{answer:?}");
        assert!(!shown.contains("openai-ok"));

        let anthropic = Arc::new(MockTransport::ok(
            r#"{"content":[{"type":"text","text":"anthropic-ok"}]}"#,
        ));
        let client = client_with("anthropic/home", Arc::clone(&anthropic));
        let target = HostedTarget {
            kind: HostedKind::Anthropic,
            model: "claude-test",
            key_name: "anthropic/home",
            prompt: "hi",
        };
        let answer = client.complete(&target).expect("anthropic");
        assert_eq!(answer.text, "anthropic-ok");
        assert_eq!(
            *anthropic.last_host.lock().expect("host"),
            "api.anthropic.com"
        );
        assert_eq!(*anthropic.last_path.lock().expect("path"), "/v1/messages");
    }

    #[test]
    fn debug_and_errors_do_not_hold_hidden_bytes() {
        let err = HostedClientError::MissingKey.to_string();
        assert!(!err.contains("hidden-bytes-xyz"));
        let reply = HostedHttpReply {
            status: 200,
            body: "hidden-answer-xyz".to_string(),
            tls13: true,
            group: Some(REQUIRED_KX_GROUP.to_string()),
        };
        let shown = format!("{reply:?}");
        assert!(!shown.contains("hidden-answer-xyz"));
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    #[test]
    fn linux_system_roots_use_the_pem_bundles() {
        let roots = super::load_system_roots().expect("linux pem roots");
        assert!(!roots.is_empty());
        super::LiveHostedTransport::new().expect("linux pem transport");
    }

    #[test]
    fn live_tls_refuses_a_classical_group_and_accepts_the_pq_group() {
        let (ca_pem, cert_der, key_der) = mint_cert();
        let classical = serve_once(cert_der.clone(), key_der.clone(), false, true);
        let client = HostedClient::new()
            .with_store(Box::new(MapStore {
                name: "openai/home".to_string(),
                held: b"hidden-bytes-xyz".to_vec(),
            }))
            .with_transport(Box::new(
                super::LiveHostedTransport::with_pem_roots([ca_pem.as_bytes()]).expect("roots"),
            ))
            .with_endpoint("127.0.0.1", classical);
        let err = client.complete(&target()).expect_err("classical");
        assert_eq!(err, HostedClientError::ClassicalFallback);

        let (ca_pem, cert_der, key_der) = mint_cert();
        let pq = serve_once(cert_der, key_der, true, true);
        let client = HostedClient::new()
            .with_store(Box::new(MapStore {
                name: "openai/home".to_string(),
                held: b"hidden-bytes-xyz".to_vec(),
            }))
            .with_transport(Box::new(
                super::LiveHostedTransport::with_pem_roots([ca_pem.as_bytes()]).expect("roots"),
            ))
            .with_endpoint("127.0.0.1", pq);
        let answer = client.complete(&target()).expect("pq");
        assert_eq!(answer.text, "live-ok");
    }

    fn mint_cert() -> (String, Vec<u8>, Vec<u8>) {
        use std::net::{IpAddr, Ipv4Addr};

        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).expect("key");
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).expect("params");
        params.subject_alt_names = vec![rcgen::SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST))];
        params.distinguished_name = rcgen::DistinguishedName::new();
        let cert = params.self_signed(&key).expect("cert");
        (cert.pem(), cert.der().to_vec(), key.serialize_der())
    }

    fn serve_once(cert_der: Vec<u8>, key_der: Vec<u8>, post_quantum: bool, tls13: bool) -> u16 {
        use rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384;
        use rustls::crypto::aws_lc_rs::default_provider;
        use rustls::crypto::aws_lc_rs::kx_group::{X25519, X25519MLKEM768};
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        use rustls::server::ServerConnection;
        use rustls::ServerConfig;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::Arc;
        use std::thread;

        let kx = if post_quantum {
            vec![X25519MLKEM768]
        } else {
            vec![X25519]
        };
        let provider = Arc::new(rustls::crypto::CryptoProvider {
            cipher_suites: vec![TLS13_AES_256_GCM_SHA384],
            kx_groups: kx,
            ..default_provider()
        });
        let cert = CertificateDer::from(cert_der);
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der));
        let builder = ServerConfig::builder_with_provider(provider);
        let versions: &[&rustls::SupportedProtocolVersion] = if tls13 {
            &[&rustls::version::TLS13]
        } else {
            &[&rustls::version::TLS12]
        };
        let server_cfg = builder
            .with_protocol_versions(versions)
            .expect("versions")
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)
            .expect("cert");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = listener.accept() else {
                return;
            };
            let mut conn = match ServerConnection::new(Arc::new(server_cfg)) {
                Ok(conn) => conn,
                Err(_) => return,
            };
            if conn.complete_io(&mut sock).is_err() {
                return;
            }
            while conn.is_handshaking() {
                if conn.complete_io(&mut sock).is_err() {
                    return;
                }
            }
            let mut tls = rustls::StreamOwned::new(conn, sock);
            let mut buf = [0u8; 4096];
            let _ = tls.read(&mut buf);
            let body = r#"{"choices":[{"message":{"content":"live-ok"}}]}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = tls.write_all(reply.as_bytes());
        });
        port
    }

    #[test]
    fn header_text_rejects_crlf_and_control_bytes() {
        let target = target();
        for bytes in [
            b"abc\r\nX: 1".as_slice(),
            b"abc\ndef".as_slice(),
            b"abc\tdef".as_slice(),
            b"abc\x7f".as_slice(),
            b"".as_slice(),
        ] {
            let held = SecretBytes::new(bytes.to_vec());
            assert_eq!(
                build_request(&target, &held).err(),
                Some(HostedClientError::MissingKey)
            );
        }
        let held = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        assert!(build_request(&target, &held).is_ok());
    }

    #[test]
    fn request_buffer_wipes_the_api_key() {
        let held = SecretBytes::new(b"hidden-bytes-xyz".to_vec());
        let headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        let mut request = http_request(
            "api.openai.com",
            "/v1/chat/completions",
            &headers,
            HostedAuth::Bearer(&held),
            "{}",
        );
        assert!(request
            .as_bytes()
            .windows(b"hidden-bytes-xyz".len())
            .any(|window| window == b"hidden-bytes-xyz"));
        request.wipe();
        assert!(request.as_bytes().iter().all(|byte| *byte == 0));
        assert!(!request
            .as_bytes()
            .windows(b"hidden-bytes-xyz".len())
            .any(|window| window == b"hidden-bytes-xyz"));
    }

    #[test]
    fn content_length_over_the_body_limit_is_refused() {
        let raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            super::BODY_LIMIT + 1
        );
        let mut io = Cursor::new(raw.into_bytes());
        assert_eq!(read_http_body(&mut io), Err(HostedClientError::BadAnswer));
    }

    #[test]
    fn chunked_body_decodes_under_the_body_limit() {
        let raw = concat!(
            "HTTP/1.1 200 OK\r\n",
            "Transfer-Encoding: chunked\r\n",
            "\r\n",
            "5\r\nhello\r\n",
            "6\r\n world\r\n",
            "0\r\n\r\n"
        );
        let mut io = Cursor::new(raw.as_bytes());
        let (status, body) = read_http_body(&mut io).expect("chunked");
        assert_eq!(status, 200);
        assert_eq!(body, "hello world");
    }
}
