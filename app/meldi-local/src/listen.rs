// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Loopback listener. TLS 1.3 only.
//! The only key exchange is X25519MLKEM768.
//! The only cipher suite is TLS13_AES_256_GCM_SHA384.
//! There is no plain HTTP and no ::1 bind.
//! The certificate signature is ECDSA P-384 with SHA-384. That is carry LM-2.
//! Owner decision: Zachary Springer chose Option D in the Dev Tech Lead chat, 2026-12-14 11:18 CT, relayed by Dev Tech Lead.
//! See ADR-0014.
//! The client pins the SHA-384 digest of the certificate DER.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
#[cfg(test)]
use std::sync::Weak;
use std::time::{Duration, Instant};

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
const IO_BUDGET: Duration = Duration::from_secs(5);

#[cfg(test)]
thread_local! {
    static FAIL_SERVER_CONFIG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn set_fail_server_config(value: bool) {
    FAIL_SERVER_CONFIG.with(|cell| cell.set(value));
}

#[cfg(test)]
fn take_fail_server_config() -> bool {
    FAIL_SERVER_CONFIG.with(|cell| cell.replace(false))
}
const ACCEPT_POLL: Duration = Duration::from_millis(20);

const LABEL_BIND: &str = "listen-deny-bind";
const LABEL_HOST: &str = "listen-deny-host";
const LABEL_ORIGIN: &str = "listen-deny-origin";
const LABEL_AUTH: &str = "listen-deny-auth";
const LABEL_PEER: &str = "listen-deny-peer";
const LABEL_CAP: &str = "listen-deny-cap";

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
    Timeout,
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
            Self::Timeout => "the listener timed out",
        };
        formatter.write_str(text)
    }
}

struct Inner {
    listener: TcpListener,
    token: ListenToken,
    config: Arc<ServerConfig>,
    pin_hex: String,
    port: u16,
    dir: PathBuf,
    active: AtomicUsize,
    stop: Arc<AtomicBool>,
}

/// Deletes the listen files when the last owner drops.
/// `serve_one` holds the owner, so this guard cannot run during that call.
struct ListenCleanup {
    dir: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Drop for ListenCleanup {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_file(self.dir.join("listen-token"));
        let _ = std::fs::remove_file(self.dir.join("listen-cert.sha384"));
    }
}

/// One loopback TLS listener.
/// `serve_one` borrows this value. Drop does not run during that call.
/// The last owner sets the stop flag and deletes `listen-token` and `listen-cert.sha384`.
/// A cloned owner does not delete those files.
/// `stop` deletes the same two files. `stop` has no audit handle. The unlink is the stop record.
/// The listen socket closes when the last owner of the value drops. That releases the port.
pub struct LoopbackListener {
    cleanup: Arc<ListenCleanup>,
    inner: Arc<Inner>,
}

impl Clone for LoopbackListener {
    fn clone(&self) -> Self {
        Self {
            cleanup: Arc::clone(&self.cleanup),
            inner: Arc::clone(&self.inner),
        }
    }
}

#[cfg(test)]
struct ServeHandle {
    inner: Weak<Inner>,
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
        let config = match server_config(&cert) {
            Ok(config) => config,
            Err(_) => {
                unlink_listen_files(owner_dir);
                return Err(ListenError::Cert);
            }
        };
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
        let stop = Arc::new(AtomicBool::new(false));
        let dir = owner_dir.to_path_buf();
        Ok(Self {
            cleanup: Arc::new(ListenCleanup {
                dir: dir.clone(),
                stop: Arc::clone(&stop),
            }),
            inner: Arc::new(Inner {
                listener,
                token,
                config: Arc::new(config),
                pin_hex,
                port,
                dir,
                active: AtomicUsize::new(0),
                stop,
            }),
        })
    }

    pub fn port(&self) -> u16 {
        self.inner.port
    }

    pub fn pin_hex(&self) -> &str {
        &self.inner.pin_hex
    }

    /// The bearer token stays in this process. The page does not receive it.
    pub fn bearer_hex(&self) -> String {
        String::from_utf8_lossy(&self.inner.token.hex).into_owned()
    }

    #[cfg(test)]
    fn local_addr(&self) -> Result<SocketAddr, ListenError> {
        self.inner
            .listener
            .local_addr()
            .map_err(|_| ListenError::Io)
    }

    /// Unblock `serve_one` while it waits in accept.
    /// This call deletes `listen-token` and `listen-cert.sha384`.
    /// Drop deletes the same two files again.
    pub fn stop(&self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        unlink_listen_files(&self.inner.dir);
    }

    pub fn serve_one(&self, owner_id: &str, audit: &mut dyn AuditPort) -> Result<(), ListenError> {
        self.serve_for(owner_id, audit, IO_BUDGET)
    }

    fn serve_for(
        &self,
        owner_id: &str,
        audit: &mut dyn AuditPort,
        budget: Duration,
    ) -> Result<(), ListenError> {
        let (stream, peer) = accept_one(&self.inner.listener, self.inner.stop.as_ref())?;
        serve_accepted(&self.inner, stream, peer, owner_id, audit, budget)
    }

    #[cfg(test)]
    fn serve_handle(&self) -> ServeHandle {
        ServeHandle {
            inner: Arc::downgrade(&self.inner),
        }
    }

    #[cfg(test)]
    fn set_active(&self, count: usize) {
        self.inner.active.store(count, Ordering::SeqCst);
    }
}

#[cfg(test)]
impl ServeHandle {
    fn serve_one(&self, owner_id: &str, audit: &mut dyn AuditPort) -> Result<(), ListenError> {
        loop {
            let Some(inner) = self.inner.upgrade() else {
                return Err(ListenError::Stopped);
            };
            if inner.stop.load(Ordering::SeqCst) {
                return Err(ListenError::Stopped);
            }
            inner
                .listener
                .set_nonblocking(true)
                .map_err(|_| ListenError::Io)?;
            match inner.listener.accept() {
                Ok((stream, peer)) => {
                    return serve_accepted(&inner, stream, peer, owner_id, audit, IO_BUDGET);
                }
                Err(err)
                    if err.kind() == ErrorKind::WouldBlock
                        || err.kind() == ErrorKind::Interrupted =>
                {
                    drop(inner);
                    std::thread::sleep(ACCEPT_POLL);
                }
                Err(_) => return Err(ListenError::Io),
            }
        }
    }
}

fn accept_one(
    listener: &TcpListener,
    stop: &AtomicBool,
) -> Result<(TcpStream, SocketAddr), ListenError> {
    listener
        .set_nonblocking(true)
        .map_err(|_| ListenError::Io)?;
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err(ListenError::Stopped);
        }
        match listener.accept() {
            Ok(pair) => return Ok(pair),
            Err(err)
                if err.kind() == ErrorKind::WouldBlock || err.kind() == ErrorKind::Interrupted =>
            {
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(_) => return Err(ListenError::Io),
        }
    }
}

fn serve_accepted(
    inner: &Inner,
    stream: TcpStream,
    peer: SocketAddr,
    owner_id: &str,
    audit: &mut dyn AuditPort,
    budget: Duration,
) -> Result<(), ListenError> {
    stream.set_nonblocking(false).map_err(|_| ListenError::Io)?;
    if let Some(label) = peer_deny_label(peer.ip()) {
        if audit_label(audit, owner_id, label).is_err() {
            inner.stop.store(true, Ordering::SeqCst);
            return Err(ListenError::Audit);
        }
        return Err(ListenError::Peer);
    }
    if let Some(label) = cap_deny_label(inner.active.load(Ordering::SeqCst)) {
        if audit_label(audit, owner_id, label).is_err() {
            inner.stop.store(true, Ordering::SeqCst);
            return Err(ListenError::Audit);
        }
        return Ok(());
    }
    inner.active.fetch_add(1, Ordering::SeqCst);
    let result = handle_stream(inner, stream, owner_id, audit, Instant::now() + budget);
    inner.active.fetch_sub(1, Ordering::SeqCst);
    result
}

fn handle_stream(
    inner: &Inner,
    mut stream: TcpStream,
    owner_id: &str,
    audit: &mut dyn AuditPort,
    deadline: Instant,
) -> Result<(), ListenError> {
    let mut tls = ServerConnection::new(Arc::clone(&inner.config)).map_err(|_| ListenError::Io)?;
    let mut tls_stream = rustls::Stream::new(&mut tls, &mut stream);
    let request = match read_http(&mut tls_stream, deadline) {
        Ok(request) => request,
        Err(ReadStop::TimedOut) => return Err(ListenError::Timeout),
        Err(ReadStop::Status(status)) => {
            if audit_label(audit, owner_id, status.label).is_err() {
                inner.stop.store(true, Ordering::SeqCst);
                return Err(ListenError::Audit);
            }
            let _ = write_status(&mut tls_stream, status.code, status.body, deadline);
            return Ok(());
        }
    };
    if pq_choice(tls_stream.conn).is_err() {
        return Err(ListenError::Cert);
    }
    let decision = decide(&request, inner.port, &inner.token);
    if decision.code != 200 && audit_label(audit, owner_id, decision.label).is_err() {
        inner.stop.store(true, Ordering::SeqCst);
        return Err(ListenError::Audit);
    }
    write_status(&mut tls_stream, decision.code, decision.body, deadline)
}

fn unlink_listen_files(dir: &Path) {
    let _ = std::fs::remove_file(dir.join("listen-token"));
    let _ = std::fs::remove_file(dir.join("listen-cert.sha384"));
}

fn server_config(cert: &LoopbackCert) -> Result<ServerConfig, rustls::Error> {
    #[cfg(test)]
    if take_fail_server_config() {
        return Err(rustls::Error::General("test config".into()));
    }
    let der = CertificateDer::from(cert.der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.pkcs8().to_vec()));
    let mut config = ServerConfig::builder_with_provider(Arc::new(local_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![der], key)?;
    config.send_tls13_tickets = 0;
    Ok(config)
}

fn pq_choice(
    state: &rustls::CommonState,
) -> Result<(rustls::CipherSuite, rustls::NamedGroup), ListenError> {
    let suite = state
        .negotiated_cipher_suite()
        .map(|suite| suite.suite())
        .ok_or(ListenError::Cert)?;
    let group = state
        .negotiated_key_exchange_group()
        .map(|group| group.name())
        .ok_or(ListenError::Cert)?;
    if suite != rustls::CipherSuite::TLS13_AES_256_GCM_SHA384
        || group != rustls::NamedGroup::X25519MLKEM768
    {
        return Err(ListenError::Cert);
    }
    Ok((suite, group))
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

/// `Ok(true)` means `/health` returned 200 on TLS 1.3 with `X25519MLKEM768`.
pub fn health_is_pq(port: u16, token_hex: &str, pin_hex: &str) -> Result<bool, ListenError> {
    let got = exchange(
        port,
        pin_hex,
        &health_request(port, token_hex),
        local_provider(),
        &rustls::version::TLS13,
    )?;
    Ok(got.status == 200
        && got.suite == rustls::CipherSuite::TLS13_AES_256_GCM_SHA384
        && got.group == rustls::NamedGroup::X25519MLKEM768)
}

fn health_request(port: u16, token_hex: &str) -> String {
    format!(
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token_hex}\r\nConnection: close\r\n\r\n"
    )
}

/// Send one pinned `GET /health`. A pin mismatch fails closed.
pub fn request_health(port: u16, token_hex: &str, pin_hex: &str) -> Result<u16, ListenError> {
    let request = health_request(port, token_hex);
    exchange(
        port,
        pin_hex,
        &request,
        local_provider(),
        &rustls::version::TLS13,
    )
    .map(|got| got.status)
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
    exchange(port, pin_hex, &request, provider, version).map(|got| got.status)
}

struct Exchange {
    status: u16,
    #[cfg_attr(not(test), allow(dead_code))]
    text: String,
    #[cfg_attr(not(test), allow(dead_code))]
    suite: rustls::CipherSuite,
    #[cfg_attr(not(test), allow(dead_code))]
    group: rustls::NamedGroup,
}

fn open_tls(
    port: u16,
    pin_hex: &str,
    provider: rustls::crypto::CryptoProvider,
    version: &'static rustls::SupportedProtocolVersion,
) -> Result<(ClientConnection, TcpStream), ListenError> {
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
    let connection =
        ClientConnection::new(Arc::new(config), name).map_err(|_| ListenError::Cert)?;
    let tcp = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .map_err(|_| ListenError::Io)?;
    tcp.set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|_| ListenError::Io)?;
    tcp.set_write_timeout(Some(READ_TIMEOUT))
        .map_err(|_| ListenError::Io)?;
    Ok((connection, tcp))
}

fn exchange(
    port: u16,
    pin_hex: &str,
    request: &str,
    provider: rustls::crypto::CryptoProvider,
    version: &'static rustls::SupportedProtocolVersion,
) -> Result<Exchange, ListenError> {
    let (mut connection, mut tcp) = open_tls(port, pin_hex, provider, version)?;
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
    let (suite, group) = pq_choice(&connection)?;
    Ok(Exchange {
        status: code,
        text,
        suite,
        group,
    })
}

#[cfg(test)]
fn write_then_hold(
    port: u16,
    pin_hex: &str,
    bytes: &[u8],
    hold: Duration,
) -> Result<(), ListenError> {
    let (mut connection, mut tcp) =
        open_tls(port, pin_hex, local_provider(), &rustls::version::TLS13)?;
    let mut tls = rustls::Stream::new(&mut connection, &mut tcp);
    tls.write_all(bytes).map_err(|_| ListenError::Io)?;
    tls.flush().map_err(|_| ListenError::Io)?;
    std::thread::sleep(hold);
    Ok(())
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

enum ReadStop {
    Status(Status),
    TimedOut,
}

fn arm(stream: &TcpStream, deadline: Instant) -> Result<(), ListenError> {
    let Some(left) = deadline.checked_duration_since(Instant::now()) else {
        return Err(ListenError::Timeout);
    };
    if left.is_zero() {
        return Err(ListenError::Timeout);
    }
    stream
        .set_read_timeout(Some(left))
        .map_err(|_| ListenError::Io)?;
    stream
        .set_write_timeout(Some(left))
        .map_err(|_| ListenError::Io)?;
    Ok(())
}

fn read_http(
    stream: &mut rustls::Stream<ServerConnection, TcpStream>,
    deadline: Instant,
) -> Result<Request, ReadStop> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if buf.len() >= MAX_HEADER_BYTES {
            return Err(ReadStop::Status(denied(400, LABEL_AUTH)));
        }
        if arm(stream.sock, deadline).is_err() {
            return Err(ReadStop::TimedOut);
        }
        match stream.read(&mut byte) {
            Ok(0) => return Err(ReadStop::Status(denied(400, LABEL_AUTH))),
            Ok(_) => buf.push(byte[0]),
            Err(err) => {
                if Instant::now() >= deadline
                    || err.kind() == ErrorKind::TimedOut
                    || err.kind() == ErrorKind::WouldBlock
                {
                    return Err(ReadStop::TimedOut);
                }
                return Err(ReadStop::Status(denied(400, LABEL_AUTH)));
            }
        }
        if buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    parse_request(&buf).map_err(ReadStop::Status)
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
        if line_is_obs_fold(line) {
            return Err(denied(400, LABEL_AUTH));
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(denied(400, LABEL_AUTH));
        };
        if name_has_space(name) || !header_name_token(name) || value_has_ctl(value) {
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

fn line_is_obs_fold(line: &str) -> bool {
    matches!(line.as_bytes().first(), Some(b' ' | b'\t'))
}

fn name_has_space(name: &str) -> bool {
    name.bytes().any(|byte| byte == b' ' || byte == b'\t')
}

fn header_name_token(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(is_tchar)
}

fn is_tchar(byte: u8) -> bool {
    matches!(
        byte,
        b'!' | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'\''
            | b'*'
            | b'+'
            | b'-'
            | b'.'
            | b'^'
            | b'_'
            | b'`'
            | b'|'
            | b'~'
            | b'0'..=b'9'
            | b'A'..=b'Z'
            | b'a'..=b'z'
    )
}

fn value_has_ctl(value: &str) -> bool {
    value.bytes().any(|byte| byte < 0x20 || byte == 0x7F)
}

fn write_status(
    stream: &mut rustls::Stream<ServerConnection, TcpStream>,
    code: u16,
    body: &str,
    deadline: Instant,
) -> Result<(), ListenError> {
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
    arm(stream.sock, deadline)?;
    stream
        .write_all(head.as_bytes())
        .map_err(|_| listen_io(deadline))?;
    stream.flush().map_err(|_| listen_io(deadline))
}

fn listen_io(deadline: Instant) -> ListenError {
    if Instant::now() >= deadline {
        ListenError::Timeout
    } else {
        ListenError::Io
    }
}

fn audit_label(
    audit: &mut dyn AuditPort,
    owner_id: &str,
    label: &'static str,
) -> Result<(), AuditError> {
    audit.append(AuditRow::listen_event(owner_id, Outcome::Deny, label))
}

pub(crate) fn bind_address(host: &str, port: u16) -> Result<SocketAddr, ListenError> {
    if host != "127.0.0.1" || !(1024..=65535).contains(&port) {
        return Err(ListenError::Address);
    }
    let ip: Ipv4Addr = host.parse().map_err(|_| ListenError::Address)?;
    if ip != Ipv4Addr::LOCALHOST {
        return Err(ListenError::Address);
    }
    Ok(SocketAddr::from((ip, port)))
}

pub(crate) fn peer_allowed(ip: IpAddr) -> bool {
    ip == IpAddr::V4(Ipv4Addr::LOCALHOST)
}

fn peer_deny_label(ip: IpAddr) -> Option<&'static str> {
    if peer_allowed(ip) {
        None
    } else {
        Some(LABEL_PEER)
    }
}

fn cap_deny_label(active: usize) -> Option<&'static str> {
    if admits_connection(active) {
        None
    } else {
        Some(LABEL_CAP)
    }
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
    use super::{
        admits_connection, bind_address, peer_allowed, request_health, set_fail_server_config,
        take_fail_server_config, ListenError,
    };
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
        let request = format!(
            "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        );
        let got = super::exchange(
            port,
            &pin,
            &request,
            crate::local_provider(),
            &rustls::version::TLS13,
        )
        .expect("handshake");
        assert_eq!(got.status, 200);
        assert_eq!(got.suite, rustls::CipherSuite::TLS13_AES_256_GCM_SHA384);
        assert_eq!(got.group, rustls::NamedGroup::X25519MLKEM768);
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
            let got = super::exchange(
                port,
                &pin,
                &request,
                crate::local_provider(),
                &rustls::version::TLS13,
            )
            .expect("response");
            assert_eq!(got.status, code);
            assert!(got.text.contains("Cache-Control: no-store"));
            assert!(!got.text.contains("Access-Control-Allow-Origin"));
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
    fn stop_and_a_config_error_unlink_the_files() {
        let path = dir();
        let mut audit = MemAudit {
            rows: Arc::new(Mutex::new(Vec::new())),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        assert!(path.join("listen-token").is_file());
        assert!(path.join("listen-cert.sha384").is_file());
        listener.stop();
        assert!(!path.join("listen-token").exists());
        assert!(!path.join("listen-cert.sha384").exists());
        drop(listener);
        set_fail_server_config(true);
        let error = LoopbackListener::start(&path, 11434, "local-owner", &mut audit);
        assert_eq!(error.err(), Some(ListenError::Cert));
        assert!(!path.join("listen-token").exists());
        assert!(!path.join("listen-cert.sha384").exists());
        assert!(!take_fail_server_config());
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_clone_drop_keeps_the_listener_until_the_last_owner_drops() {
        let path = dir();
        let mut audit = MemAudit {
            rows: Arc::new(Mutex::new(Vec::new())),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.local_addr().expect("local").port();
        let token = fs::read(path.join("listen-token")).expect("token");
        let pin = fs::read(path.join("listen-cert.sha384")).expect("pin");
        let cloned = listener.clone();
        drop(cloned);
        assert_eq!(fs::read(path.join("listen-token")).expect("token"), token);
        assert_eq!(fs::read(path.join("listen-cert.sha384")).expect("pin"), pin);
        assert_eq!(listener.local_addr().expect("still bound").port(), port);
        drop(listener);
        assert!(!path.join("listen-token").exists());
        assert!(!path.join("listen-cert.sha384").exists());
        let rebound = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        assert!(rebound.is_ok());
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

    #[test]
    fn the_bound_address_is_loopback_with_a_port() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit { rows, fail: false };
        let listener = start(&path, &mut audit);
        let addr = listener.local_addr().expect("local");
        assert_eq!(addr.ip(), std::net::IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_ne!(addr.port(), 0);
        assert!(addr.port() >= 1024);
        drop(listener);
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn stop_and_drop_unblock_accept_and_release_the_port() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        let port = listener.local_addr().expect("local").port();
        thread::scope(|scope| {
            scope.spawn(|| {
                let err = listener.serve_one(
                    "local-owner",
                    &mut MemAudit {
                        rows: Arc::clone(&rows),
                        fail: false,
                    },
                );
                assert_eq!(err, Err(ListenError::Stopped));
            });
            thread::sleep(std::time::Duration::from_millis(60));
            listener.stop();
        });
        drop(listener);
        let rebound = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        assert!(rebound.is_ok());
        drop(rebound);

        let mut audit = MemAudit { rows, fail: false };
        let listener = start(&path, &mut audit);
        let port = listener.local_addr().expect("local").port();
        let handle = listener.serve_handle();
        let server = thread::spawn(move || {
            handle.serve_one(
                "local-owner",
                &mut MemAudit {
                    rows: Arc::new(Mutex::new(Vec::new())),
                    fail: false,
                },
            )
        });
        thread::sleep(std::time::Duration::from_millis(60));
        drop(listener);
        assert_eq!(server.join().expect("join"), Err(ListenError::Stopped));
        let rebound = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        assert!(rebound.is_ok());
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_slow_client_hits_the_deadline() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit { rows, fail: false };
        let listener = start(&path, &mut audit);
        let port = listener.port();
        let pin = listener.pin_hex().to_string();
        let budget = std::time::Duration::from_millis(400);
        let server = thread::spawn(move || listener.serve_for("local-owner", &mut audit, budget));
        thread::sleep(std::time::Duration::from_millis(40));
        let _ = super::write_then_hold(port, &pin, b"G", std::time::Duration::from_millis(1200));
        assert_eq!(server.join().expect("join"), Err(ListenError::Timeout));
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_full_listener_audits_cap_deny() {
        let path = dir();
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut audit = MemAudit {
            rows: Arc::clone(&rows),
            fail: false,
        };
        let listener = start(&path, &mut audit);
        listener.set_active(super::MAX_CONNS);
        let port = listener.port();
        let server = thread::spawn(move || listener.serve_one("local-owner", &mut audit));
        thread::sleep(std::time::Duration::from_millis(40));
        let _ = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port));
        server.join().expect("join").expect("serve");
        let saved = rows.lock().map(|rows| rows.clone()).unwrap_or_default();
        assert!(saved.iter().any(|row| row.action() == "listen-deny-cap"));
        let peer = super::peer_deny_label(std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST));
        assert_eq!(peer, Some("listen-deny-peer"));
        let row =
            AuditRow::listen_event("local-owner", meldi_core::Outcome::Deny, "listen-deny-peer");
        assert_eq!(row.action(), "listen-deny-peer");
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn whitespace_before_the_colon_is_rejected() {
        assert!(header_rejected("Host : 127.0.0.1:9"));
    }

    #[test]
    fn an_obs_fold_line_is_rejected() {
        assert!(header_rejected(" Host: 127.0.0.1:9"));
    }

    #[test]
    fn a_non_token_header_name_is_rejected() {
        assert!(header_rejected("Not@Name: x"));
    }

    #[test]
    fn a_control_byte_in_a_header_value_is_rejected() {
        assert!(header_rejected("X-Ok: bad\u{1}value"));
    }

    fn header_rejected(line: &str) -> bool {
        let raw = format!("GET /health HTTP/1.1\r\n{line}\r\nHost: 127.0.0.1:9\r\n\r\n");
        super::parse_request(raw.as_bytes()).is_err()
    }

    #[test]
    fn the_server_sends_no_tickets() {
        let cert = crate::tls::cert_der::generate().expect("cert");
        let config = super::server_config(&cert).expect("config");
        assert_eq!(config.send_tls13_tickets, 0);
    }
}
