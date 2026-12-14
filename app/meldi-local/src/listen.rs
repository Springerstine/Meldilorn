// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Loopback listener. TLS 1.3 only.
//! The only key exchange is X25519MLKEM768.
//! The only cipher suite is TLS13_AES_256_GCM_SHA384.
//! There is no plain HTTP and no ::1 bind.
//! The certificate signature is ECDSA P-384 with SHA-384. That is carry LM-2.
//! Zachary approved Option D on 2026-12-14.
//! The client pins the SHA-384 digest of the certificate DER.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::constant_time::verify_slices_are_equal;
use aws_lc_rs::rand;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::ServerConfig;
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, ServerConnection, SignatureScheme,
};

use meldi_core::{AuditError, AuditPort, AuditRow, Outcome};

use crate::local_provider;
use crate::tls::cert_der::{self, LoopbackCert};

const MAX_CONNS: usize = 16;
const MAX_HEADER_BYTES: usize = 8 * 1024;
const MAX_HEADERS: usize = 32;
const MAX_BODY: u64 = 64 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);

const LABEL_BIND: &str = "listen-deny-bind";
const LABEL_HOST: &str = "listen-deny-host";
const LABEL_ORIGIN: &str = "listen-deny-origin";
const LABEL_AUTH: &str = "listen-deny-auth";

/// A 32-byte bearer token. Drop overwrites the bytes.
/// This type has no Debug, Display, or Clone.
struct ListenToken {
    raw: [u8; 32],
    hex: [u8; 64],
}

impl Drop for ListenToken {
    fn drop(&mut self) {
        self.raw.fill(0);
        self.hex.fill(0);
    }
}

impl ListenToken {
    fn generate() -> Result<Self, ListenError> {
        let mut raw = [0u8; 32];
        rand::fill(&mut raw).map_err(|_| ListenError::Rand)?;
        Ok(Self::from_raw(raw))
    }

    fn from_raw(raw: [u8; 32]) -> Self {
        let mut hex = [0u8; 64];
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        for (index, byte) in raw.iter().enumerate() {
            hex[index * 2] = DIGITS[usize::from(byte >> 4)];
            hex[index * 2 + 1] = DIGITS[usize::from(byte & 0x0f)];
        }
        Self { raw, hex }
    }

    fn matches(&self, presented: &[u8]) -> bool {
        if presented.len() != 64 {
            return false;
        }
        let mut decoded = [0u8; 32];
        for index in 0..32 {
            let Some(hi) = hex_value(presented[index * 2]) else {
                return false;
            };
            let Some(lo) = hex_value(presented[index * 2 + 1]) else {
                return false;
            };
            decoded[index] = (hi << 4) | lo;
        }
        verify_slices_are_equal(&self.raw, &decoded).is_ok()
    }

    fn file_bytes(&self) -> &[u8] {
        &self.hex
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenError {
    Rand,
    Bind,
    Address,
    Peer,
    Cert,
    Io,
    Audit,
    Stopped,
}

impl std::fmt::Display for ListenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::Rand => "the listener random source failed",
            Self::Bind => "the listener bind failed",
            Self::Address => "the listener address is refused",
            Self::Peer => "the listener peer is refused",
            Self::Cert => "the listener certificate failed",
            Self::Io => "the listener connection failed",
            Self::Audit => "the listener audit row was not written",
            Self::Stopped => "the listener is stopped",
        };
        formatter.write_str(text)
    }
}

/// One loopback TLS listener. Drop unlinks the token and the pin file.
pub struct LoopbackListener {
    listener: TcpListener,
    token: ListenToken,
    config: Arc<ServerConfig>,
    pin_hex: String,
    port: u16,
    dir: PathBuf,
    active: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

impl Drop for LoopbackListener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_file(self.dir.join("listen-token"));
        let _ = std::fs::remove_file(self.dir.join("listen-cert.sha384"));
    }
}

impl LoopbackListener {
    pub fn start(
        owner_dir: &Path,
        port: u16,
        owner_id: &str,
        audit: &mut dyn AuditPort,
    ) -> Result<Self, ListenError> {
        let address = bind_address("127.0.0.1", port)?;
        let token = ListenToken::generate()?;
        let cert = cert_der::generate().map_err(|_| ListenError::Cert)?;
        let pin_hex = hex_bytes(cert.pin());
        if crate::trust::write_private_atomic(&owner_dir.join("listen-token"), token.file_bytes())
            .is_err()
        {
            return Err(ListenError::Io);
        }
        if crate::trust::write_private_atomic(
            &owner_dir.join("listen-cert.sha384"),
            pin_hex.as_bytes(),
        )
        .is_err()
        {
            let _ = std::fs::remove_file(owner_dir.join("listen-token"));
            return Err(ListenError::Io);
        }
        let config = server_config(&cert).map_err(|_| ListenError::Cert)?;
        let listener = match TcpListener::bind(address) {
            Ok(listener) => listener,
            Err(_) => {
                let _ = std::fs::remove_file(owner_dir.join("listen-token"));
                let _ = std::fs::remove_file(owner_dir.join("listen-cert.sha384"));
                let _ = audit_label(audit, owner_id, LABEL_BIND);
                return Err(ListenError::Bind);
            }
        };
        if listener.local_addr().ok() != Some(address) {
            let _ = std::fs::remove_file(owner_dir.join("listen-token"));
            let _ = std::fs::remove_file(owner_dir.join("listen-cert.sha384"));
            let _ = audit_label(audit, owner_id, LABEL_BIND);
            return Err(ListenError::Bind);
        }
        Ok(Self {
            listener,
            token,
            config: Arc::new(config),
            pin_hex,
            port,
            dir: owner_dir.to_path_buf(),
            active: Arc::new(AtomicUsize::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn pin_hex(&self) -> &str {
        &self.pin_hex
    }

    pub fn serve_one(&self, owner_id: &str, audit: &mut dyn AuditPort) -> Result<(), ListenError> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(ListenError::Stopped);
        }
        self.listener
            .set_nonblocking(false)
            .map_err(|_| ListenError::Io)?;
        let (stream, peer) = self.listener.accept().map_err(|_| ListenError::Io)?;
        if !peer_allowed(peer.ip()) {
            if audit_label(audit, owner_id, LABEL_AUTH).is_err() {
                self.stop.store(true, Ordering::SeqCst);
                return Err(ListenError::Audit);
            }
            return Err(ListenError::Peer);
        }
        if !admits_connection(self.active.load(Ordering::SeqCst)) {
            if audit_label(audit, owner_id, LABEL_AUTH).is_err() {
                self.stop.store(true, Ordering::SeqCst);
                return Err(ListenError::Audit);
            }
            return Ok(());
        }
        self.active.fetch_add(1, Ordering::SeqCst);
        let result = self.handle_stream(stream, owner_id, audit);
        self.active.fetch_sub(1, Ordering::SeqCst);
        result
    }

    fn handle_stream(
        &self,
        mut stream: TcpStream,
        owner_id: &str,
        audit: &mut dyn AuditPort,
    ) -> Result<(), ListenError> {
        stream
            .set_read_timeout(Some(READ_TIMEOUT))
            .map_err(|_| ListenError::Io)?;
        let mut tls =
            ServerConnection::new(Arc::clone(&self.config)).map_err(|_| ListenError::Io)?;
        let mut tls_stream = rustls::Stream::new(&mut tls, &mut stream);
        let request = match read_http(&mut tls_stream) {
            Ok(request) => request,
            Err(status) => {
                if audit_label(audit, owner_id, status.label).is_err() {
                    self.stop.store(true, Ordering::SeqCst);
                    return Err(ListenError::Audit);
                }
                let _ = write_status(&mut tls_stream, status.code, status.body);
                return Ok(());
            }
        };
        let decision = decide(&request, self.port, &self.token);
        if decision.code != 200 && audit_label(audit, owner_id, decision.label).is_err() {
            self.stop.store(true, Ordering::SeqCst);
            return Err(ListenError::Audit);
        }
        write_status(&mut tls_stream, decision.code, decision.body).map_err(|_| ListenError::Io)
    }
}

fn server_config(cert: &LoopbackCert) -> Result<ServerConfig, rustls::Error> {
    let der = CertificateDer::from(cert.der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.pkcs8().to_vec()));
    ServerConfig::builder_with_provider(Arc::new(local_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![der], key)
}

struct PinVerifier {
    pin: [u8; 48],
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl std::fmt::Debug for PinVerifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PinVerifier")
    }
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if !intermediates.is_empty() {
            return Err(bad_cert());
        }
        let Ok(expected) = ServerName::try_from("127.0.0.1") else {
            return Err(bad_cert());
        };
        if server_name != &expected {
            return Err(bad_cert());
        }
        let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA384, end_entity.as_ref());
        let mut got = [0u8; 48];
        got.copy_from_slice(digest.as_ref());
        if verify_slices_are_equal(&got, &self.pin).is_err() {
            return Err(bad_cert());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(bad_cert())
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP384_SHA384]
    }
}

fn bad_cert() -> rustls::Error {
    rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding)
}

/// Send one pinned `GET /health`. A pin mismatch fails closed.
pub fn request_health(port: u16, token_hex: &str, pin_hex: &str) -> Result<u16, ListenError> {
    let request = format!(
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token_hex}\r\nConnection: close\r\n\r\n"
    );
    exchange(
        port,
        pin_hex,
        &request,
        local_provider(),
        &rustls::version::TLS13,
    )
    .map(|(code, _)| code)
}

#[cfg(test)]
fn request_with_provider(
    port: u16,
    token_hex: &str,
    pin_hex: &str,
    provider: rustls::crypto::CryptoProvider,
    version: &'static rustls::SupportedProtocolVersion,
) -> Result<u16, ListenError> {
    let request = format!(
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token_hex}\r\nConnection: close\r\n\r\n"
    );
    exchange(port, pin_hex, &request, provider, version).map(|(code, _)| code)
}

fn exchange(
    port: u16,
    pin_hex: &str,
    request: &str,
    provider: rustls::crypto::CryptoProvider,
    version: &'static rustls::SupportedProtocolVersion,
) -> Result<(u16, String), ListenError> {
    let pin = decode_pin(pin_hex)?;
    let provider = Arc::new(provider);
    let verifier = Arc::new(PinVerifier {
        pin,
        provider: Arc::clone(&provider),
    });
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[version])
        .map_err(|_| ListenError::Cert)?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    let name = ServerName::try_from("127.0.0.1").map_err(|_| ListenError::Address)?;
    let mut connection =
        ClientConnection::new(Arc::new(config), name).map_err(|_| ListenError::Cert)?;
    let mut tcp = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .map_err(|_| ListenError::Io)?;
    tcp.set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|_| ListenError::Io)?;
    tcp.set_write_timeout(Some(READ_TIMEOUT))
        .map_err(|_| ListenError::Io)?;
    let mut tls = rustls::Stream::new(&mut connection, &mut tcp);
    tls.write_all(request.as_bytes())
        .map_err(|_| ListenError::Io)?;
    tls.flush().map_err(|_| ListenError::Io)?;
    let mut buf = [0u8; 512];
    let size = tls.read(&mut buf).map_err(|_| ListenError::Io)?;
    let text = std::str::from_utf8(&buf[..size])
        .map_err(|_| ListenError::Io)?
        .to_string();
    let code = parse_status(text.as_bytes())?;
    Ok((code, text))
}

fn decode_pin(text: &str) -> Result<[u8; 48], ListenError> {
    let bytes = text.as_bytes();
    if bytes.len() != 96 {
        return Err(ListenError::Cert);
    }
    let mut pin = [0u8; 48];
    for index in 0..48 {
        let Some(hi) = hex_value(bytes[index * 2]) else {
            return Err(ListenError::Cert);
        };
        let Some(lo) = hex_value(bytes[index * 2 + 1]) else {
            return Err(ListenError::Cert);
        };
        pin[index] = (hi << 4) | lo;
    }
    Ok(pin)
}

fn parse_status(bytes: &[u8]) -> Result<u16, ListenError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ListenError::Io)?;
    let mut parts = text.split_whitespace();
    let version = parts.next().ok_or(ListenError::Io)?;
    let code = parts.next().ok_or(ListenError::Io)?;
    if version != "HTTP/1.1" || code.len() != 3 {
        return Err(ListenError::Io);
    }
    code.parse().map_err(|_| ListenError::Io)
}

struct Status {
    code: u16,
    body: &'static str,
    label: &'static str,
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
}

fn decide(request: &Request, port: u16, token: &ListenToken) -> Status {
    let host = format!("127.0.0.1:{port}");
    let hosts = header_values(request, "host");
    if hosts.len() != 1 || hosts[0] != host {
        return denied(403, LABEL_HOST);
    }
    let origins = header_values(request, "origin");
    if origins.len() > 1 {
        return denied(403, LABEL_ORIGIN);
    }
    if let Some(origin) = origins.first() {
        let expected = format!("https://127.0.0.1:{port}");
        if *origin == "null" || *origin != expected {
            return denied(403, LABEL_ORIGIN);
        }
    }
    let fetches = header_values(request, "sec-fetch-site");
    if fetches.len() > 1 {
        return denied(403, LABEL_ORIGIN);
    }
    if let Some(site) = fetches.first() {
        if *site != "same-origin" && *site != "none" {
            return denied(403, LABEL_ORIGIN);
        }
    }
    let auth = header_values(request, "authorization");
    if auth.len() != 1 {
        return denied(401, LABEL_AUTH);
    }
    let Some(presented) = auth[0].strip_prefix("Bearer ") else {
        return denied(401, LABEL_AUTH);
    };
    if !token.matches(presented.as_bytes()) {
        return denied(401, LABEL_AUTH);
    }
    if request.method != "GET" && request.method != "POST" {
        return denied(405, LABEL_AUTH);
    }
    if forbidden_header(request) || content_too_large(request) {
        return denied(400, LABEL_AUTH);
    }
    if request.target != "/health" {
        return denied(404, LABEL_AUTH);
    }
    Status {
        code: 200,
        body: "ok",
        label: LABEL_AUTH,
    }
}

fn forbidden_header(request: &Request) -> bool {
    request.headers.iter().any(|(name, value)| {
        let name_lower = name.to_ascii_lowercase();
        let value_lower = value.to_ascii_lowercase();
        name_lower == "transfer-encoding"
            || name_lower == "upgrade"
            || name_lower.starts_with("sec-websocket")
            || (name_lower == "connection" && value_lower.contains("upgrade"))
            || value_lower == "websocket"
    })
}

fn content_too_large(request: &Request) -> bool {
    let values = header_values(request, "content-length");
    if values.len() > 1 {
        return true;
    }
    let Some(text) = values.first() else {
        return false;
    };
    let Ok(len) = text.parse::<u64>() else {
        return true;
    };
    len > MAX_BODY
}

fn header_values<'a>(request: &'a Request, name: &str) -> Vec<&'a str> {
    request
        .headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
        .collect()
}

fn read_http(stream: &mut rustls::Stream<ServerConnection, TcpStream>) -> Result<Request, Status> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if buf.len() >= MAX_HEADER_BYTES {
            return Err(denied(400, LABEL_AUTH));
        }
        match stream.read(&mut byte) {
            Ok(0) => return Err(denied(400, LABEL_AUTH)),
            Ok(_) => buf.push(byte[0]),
            Err(_) => return Err(denied(400, LABEL_AUTH)),
        }
        if buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    parse_request(&buf)
}

fn parse_request(bytes: &[u8]) -> Result<Request, Status> {
    let text = std::str::from_utf8(bytes).map_err(|_| denied(400, LABEL_AUTH))?;
    let mut lines = text.split("\r\n");
    let start = lines.next().ok_or_else(|| denied(400, LABEL_AUTH))?;
    let mut parts = start.split(' ');
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("");
    if parts.next().is_some()
        || version != "HTTP/1.1"
        || target.is_empty()
        || method.is_empty()
        || !method.bytes().all(|byte| byte.is_ascii_alphabetic())
    {
        return Err(denied(400, LABEL_AUTH));
    }
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if headers.len() >= MAX_HEADERS {
            return Err(denied(400, LABEL_AUTH));
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(denied(400, LABEL_AUTH));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(denied(400, LABEL_AUTH));
        }
        headers.push((name.to_string(), value.trim().to_string()));
    }
    Ok(Request {
        method: method.to_string(),
        target: target.to_string(),
        headers,
    })
}

fn denied(code: u16, label: &'static str) -> Status {
    Status {
        code,
        body: "denied",
        label,
    }
}

fn write_status(
    stream: &mut rustls::Stream<ServerConnection, TcpStream>,
    code: u16,
    body: &str,
) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.flush()
}

fn audit_label(
    audit: &mut dyn AuditPort,
    owner_id: &str,
    label: &'static str,
) -> Result<(), AuditError> {
    audit.append(AuditRow::listen_event(owner_id, Outcome::Deny, label))
}

pub fn bind_address(host: &str, port: u16) -> Result<SocketAddr, ListenError> {
    if host != "127.0.0.1" || !(1024..=65535).contains(&port) {
        return Err(ListenError::Address);
    }
    let ip: Ipv4Addr = host.parse().map_err(|_| ListenError::Address)?;
    if ip != Ipv4Addr::LOCALHOST {
        return Err(ListenError::Address);
    }
    Ok(SocketAddr::from((ip, port)))
}

pub fn peer_allowed(ip: IpAddr) -> bool {
    ip == IpAddr::V4(Ipv4Addr::LOCALHOST)
}

pub fn admits_connection(active: usize) -> bool {
    active < MAX_CONNS
}

fn hex_bytes(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{admits_connection, bind_address, peer_allowed, request_health, ListenError};
    use crate::listen::LoopbackListener;
    use meldi_core::{AuditError, AuditPort, AuditRow};
    use std::fs;
    use std::net::{Ipv4Addr, TcpListener};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    struct MemAudit {
        rows: Arc<Mutex<Vec<AuditRow>>>,
        fail: bool,
    }

    impl AuditPort for MemAudit {
        fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
            if self.fail {
                return Err(AuditError);
            }
            match self.rows.lock() {
                Ok(mut rows) => rows.push(row),
                Err(poison) => poison.into_inner().push(row),
            }
            Ok(())
        }
    }

    fn dir() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("meldi-listen-{id}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("dir");
        path
    }

    fn start(path: &std::path::Path, audit: &mut MemAudit) -> LoopbackListener {
        for _ in 0..8 {
            let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("probe");
            let port = probe.local_addr().expect("port").port();
            drop(probe);
            if let Ok(listener) = LoopbackListener::start(path, port, "local-owner", audit) {
                return listener;
            }
        }
        panic!("no free loopback port");
    }

    #[test]
    fn bind_accepts_only_localhost_and_a_high_port() {
        assert!(bind_address("127.0.0.1", 8443).is_ok());
        assert_eq!(bind_address("", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("0.0.0.0", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("::", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("::1", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("localhost", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("127.0.0.2", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("10.1.2.3", 8443), Err(ListenError::Address));
        assert_eq!(bind_address("127.0.0.1", 80), Err(ListenError::Address));
        assert_eq!(bind_address("127.0.0.1", 0), Err(ListenError::Address));
    }

    #[test]
    fn the_connection_cap_is_sixteen() {
        assert!(admits_connection(15));
        assert!(!admits_connection(16));
        assert!(peer_allowed(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(!peer_allowed(std::net::IpAddr::V4(Ipv4Addr::new(
            127, 0, 0, 2
        ))));
        assert!(!peer_allowed(std::net::IpAddr::V6(
            std::net::Ipv6Addr::LOCALHOST
        )));
    }

    #[test]
    fn a_pinned_handshake_reaches_health_and_a_wrong_pin_fails() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let token = fs::read_to_string(path.join("listen-token")).expect("token");
        assert_eq!(token.len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(path.join("listen-token"))
                .expect("meta")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
            let pin_mode = fs::metadata(path.join("listen-cert.sha384"))
                .expect("pin meta")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(pin_mode, 0o600);
        }
        let server = thread::spawn(move || listener.serve_one("local-owner", &mut audit));
        let status = request_health(port, &token, &pin).expect("handshake");
        assert_eq!(status, 200);
        server.join().expect("join").expect("serve");
        let wrong = "ab".repeat(48);
        let listener = start(
            &path,
            &mut MemAudit {
                rows: Arc::clone(&rows),
                fail: false,
            },
        );
        let port = listener.port();
        let token = fs::read_to_string(path.join("listen-token")).expect("token");
        let server = thread::spawn(move || {
            listener.serve_one(
                "local-owner",
                &mut MemAudit {
                    rows: Arc::clone(&rows),
                    fail: false,
                },
            )
        });
        assert!(request_health(port, &token, &wrong).is_err());
        let _ = server.join();
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_classical_client_fails_the_handshake() {
        use rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384;
        use rustls::crypto::aws_lc_rs::default_provider;
        use rustls::crypto::aws_lc_rs::kx_group::X25519;
        use rustls::crypto::CryptoProvider;

        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let token = fs::read_to_string(path.join("listen-token")).expect("token");
        let server = thread::spawn(move || listener.serve_one("local-owner", &mut audit));
        let classical = CryptoProvider {
            cipher_suites: vec![TLS13_AES_256_GCM_SHA384],
            kx_groups: vec![X25519],
            ..default_provider()
        };
        let result =
            super::request_with_provider(port, &token, &pin, classical, &rustls::version::TLS13);
        assert!(result.is_err());
        let _ = server.join();
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn http_checks_fail_closed_in_order() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let token = fs::read_to_string(path.join("listen-token")).expect("token");
        let rounds = 12;
        let server = thread::spawn(move || {
            let mut last = Ok(());
            for _ in 0..rounds {
                last = listener.serve_one("local-owner", &mut audit);
                if last.is_err() {
                    break;
                }
            }
            last
        });
        let host = format!("127.0.0.1:{port}");
        let auth = format!("Authorization: Bearer {token}");
        let mut headers = String::new();
        for index in 0..33 {
            headers.push_str(&format!("X-H{index}: v\r\n"));
        }
        let cases = [
            (
                format!("GET /health HTTP/1.1\r\nHost: 127.0.0.2:{port}\r\n{auth}\r\n\r\n"),
                403,
                "listen-deny-host",
            ),
            (
                format!("GET /health HTTP/1.1\r\nHost: {host}\r\nOrigin: null\r\n{auth}\r\n\r\n"),
                403,
                "listen-deny-origin",
            ),
            (
                format!("GET /health HTTP/1.1\r\nHost: {host}\r\nSec-Fetch-Site: cross-site\r\n{auth}\r\n\r\n"),
                403,
                "listen-deny-origin",
            ),
            (
                format!("OPTIONS /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\n\r\n"),
                405,
                "listen-deny-auth",
            ),
            (
                format!("POST /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\nTransfer-Encoding: chunked\r\n\r\n"),
                400,
                "listen-deny-auth",
            ),
            (
                format!("GET /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\nUpgrade: websocket\r\n\r\n"),
                400,
                "listen-deny-auth",
            ),
            (
                format!("GET /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\nSec-WebSocket-Key: x\r\n\r\n"),
                400,
                "listen-deny-auth",
            ),
            (
                format!("POST /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\nContent-Length: 65537\r\n\r\n"),
                400,
                "listen-deny-auth",
            ),
            (
                format!("GET /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\n{headers}\r\n"),
                400,
                "listen-deny-auth",
            ),
            (
                format!("POST /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\n\r\n"),
                200,
                "",
            ),
            (
                format!("GET /missing HTTP/1.1\r\nHost: {host}\r\n{auth}\r\n\r\n"),
                404,
                "listen-deny-auth",
            ),
            (
                format!(
                    "GET /health HTTP/1.1\r\nHost: {host}\r\n{auth}\r\nX-Big: {}\r\n\r\n",
                    "a".repeat(9000)
                ),
                400,
                "listen-deny-auth",
            ),
        ];
        for (request, code, label) in cases {
            let before = rows.lock().map(|rows| rows.len()).unwrap_or(0);
            let (status, text) = super::exchange(
                port,
                &pin,
                &request,
                crate::local_provider(),
                &rustls::version::TLS13,
            )
            .expect("response");
            assert_eq!(status, code);
            assert!(text.contains("Cache-Control: no-store"));
            assert!(!text.contains("Access-Control-Allow-Origin"));
            if label.is_empty() {
                let after = rows.lock().map(|rows| rows.len()).unwrap_or(0);
                assert_eq!(before, after);
            } else {
                let saved = rows.lock().map(|rows| rows.clone()).unwrap_or_default();
                assert_eq!(saved.last().map(|row| row.action()), Some(label));
            }
        }
        server.join().expect("join").expect("serve");
        assert!(!path.join("listen-token").exists());
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn health_without_a_token_is_denied() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let server = thread::spawn(move || listener.serve_one("local-owner", &mut audit));
        let status = request_health(port, &"ab".repeat(32), &pin).expect("status");
        assert_eq!(status, 401);
        server.join().expect("join").expect("serve");
        let saved = rows.lock().map(|rows| rows.clone()).unwrap_or_default();
        assert!(saved.iter().any(|row| row.action() == "listen-deny-auth"));
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_failed_bind_unlinks_the_token_and_audits() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("probe");
        let port = probe.local_addr().expect("port").port();
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let error = LoopbackListener::start(&path, port, "local-owner", &mut audit);
        assert_eq!(error.err(), Some(ListenError::Bind));
        assert!(!path.join("listen-token").exists());
        assert!(!path.join("listen-cert.sha384").exists());
        let saved = rows.lock().map(|rows| rows.clone()).unwrap_or_default();
        assert!(saved.iter().any(|row| row.action() == "listen-deny-bind"));
        drop(probe);
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn an_audit_failure_stops_the_listener() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let mut deny_audit = MemAudit { rows, fail: true };
        let server = thread::spawn(move || listener.serve_one("local-owner", &mut deny_audit));
        let _ = request_health(port, &"cd".repeat(32), &pin);
        let served = server.join().expect("join");
        assert_eq!(served, Err(ListenError::Audit));
        let _ = fs::remove_dir_all(&path);
    }
}
