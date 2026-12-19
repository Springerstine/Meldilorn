// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use meldi_local::{
    BenchSamplePort, ClientError, LocalClient, LocalKind, LocalModelPort, LocalTarget, LoopDepth,
    LoopDepthStatus,
};

fn read_request(sock: &mut TcpStream) -> String {
    let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = Vec::new();
    let mut tmp = [0_u8; 1024];
    loop {
        let n = sock.read(&mut tmp).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(end) = header_end(&buf) {
            let headers = String::from_utf8_lossy(&buf[..end]);
            let need = content_length(&headers);
            if buf.len() - end >= need {
                break;
            }
        }
        if buf.len() > 8192 {
            break;
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

fn header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|mark| mark == b"\r\n\r\n")
        .map(|i| i + 4)
}

fn content_length(headers: &str) -> usize {
    headers
        .lines()
        .find_map(|line| {
            let rest = line
                .strip_prefix("content-length:")
                .or_else(|| line.strip_prefix("Content-Length:"))?;
            rest.trim().parse().ok()
        })
        .unwrap_or(0)
}

fn serve(hits: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut sock, _)) = listener.accept() else {
                break;
            };
            let req = read_request(&mut sock);
            hits.lock().expect("hits").push(req.clone());
            let status = if req.contains("\"model\":\"primary\"") {
                503
            } else {
                200
            };
            let body = if status == 200 { "local-ok" } else { "no" };
            let resp = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        }
    });
    format!("http://127.0.0.1:{port}")
}

#[test]
fn a_fake_local_server_answers_one_request() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::new();
    let answer = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "primary-ok",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect("answer");
    assert_eq!(answer.text, "local-ok");
    assert!(!answer.used_fallback);
    let seen = hits.lock().expect("hits");
    assert_eq!(seen.len(), 1);
    assert!(seen[0].contains("/api/generate"));
    assert!(seen[0].contains("primary-ok"));
}

#[test]
fn llama_cpp_uses_the_chat_path() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::new();
    let answer = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::LlamaCpp,
            model: "chat-ok",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect("answer");
    assert_eq!(answer.text, "local-ok");
    let seen = hits.lock().expect("hits");
    assert!(seen[0].contains("/v1/chat/completions"));
}

#[test]
fn a_named_fallback_runs_after_the_primary_fails() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::new();
    let answer = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect("fallback");
    assert!(answer.used_fallback);
    assert_eq!(answer.text, "local-ok");
    assert_eq!(answer.loop_depth_status, LoopDepthStatus::RuntimeDefault);
    let seen = hits.lock().expect("hits");
    assert_eq!(seen.len(), 2);
    assert!(seen[1].contains("\"model\":\"fallback\""));
}

#[test]
fn a_missing_fallback_is_an_error() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::new();
    let err = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("missing");
    assert_eq!(err, ClientError::Unreachable);
    assert_eq!(err.to_string(), "the model is unreachable");
    assert_eq!(hits.lock().expect("hits").len(), 1);
}

#[test]
fn a_redirect_off_loopback_fails_closed() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = Arc::clone(&hits);
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else {
            return;
        };
        hits2.fetch_add(1, Ordering::SeqCst);
        let _ = read_request(&mut sock);
        let resp = "HTTP/1.1 302 Found\r\nLocation: http://example.com/off\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = sock.write_all(resp.as_bytes());
    });
    let client = LocalClient::new();
    let err = client
        .complete(&LocalTarget {
            base: &format!("http://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "stay",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("redirect");
    assert_eq!(err, ClientError::Unreachable);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn https_connect_refused_is_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let client = LocalClient::new()
        .with_tls_roots([any_root_pem()])
        .expect("roots");
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("refused");
    assert_eq!(err, ClientError::Unreachable);
}

#[test]
fn https_timeout_runs_the_fallback() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = Arc::clone(&hits);
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    thread::spawn(move || {
        for _ in 0..2 {
            let Ok((sock, _)) = listener.accept() else {
                break;
            };
            hits2.fetch_add(1, Ordering::SeqCst);
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(2));
                drop(sock);
            });
        }
    });
    let client = LocalClient::with_timeout(Duration::from_millis(200))
        .expect("budget")
        .with_tls_roots([any_root_pem()])
        .expect("roots");
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("timeout");
    assert_eq!(err, ClientError::Unreachable);
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}

#[test]
fn https_handshake_failure_is_tls_failed() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = Arc::clone(&hits);
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut sock, _)) = listener.accept() else {
                break;
            };
            hits2.fetch_add(1, Ordering::SeqCst);
            let _ = sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        }
    });
    let client = LocalClient::new()
        .with_tls_roots([any_root_pem()])
        .expect("roots");
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("tls");
    assert_eq!(err, ClientError::TlsFailed);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn a_new_client_does_not_open_a_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("nonblock");
    let _client = LocalClient::new();
    match listener.accept() {
        Err(err) if err.kind() == ErrorKind::WouldBlock => {}
        Ok(_) => panic!("accepted"),
        Err(err) => panic!("{err}"),
    }
}

#[test]
fn the_client_ignores_proxy_env() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let _all = EnvGuard::set("ALL_PROXY", "http://127.0.0.1:1");
    let _http = EnvGuard::set("HTTP_PROXY", "http://127.0.0.1:1");
    let _https = EnvGuard::set("HTTPS_PROXY", "http://127.0.0.1:1");
    let client = LocalClient::new();
    let answer = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "proxy-ok",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect("direct");
    assert_eq!(
        std::env::var("ALL_PROXY").expect("still set"),
        "http://127.0.0.1:1"
    );
    assert_eq!(answer.text, "local-ok");
    assert_eq!(hits.lock().expect("hits").len(), 1);
}

#[test]
fn a_large_body_is_an_error() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::with_body_limit(4).expect("limit");
    let err = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "big",
            fallback_model: Some("also-big"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("big");
    assert_eq!(err, ClientError::BodyTooLarge);
    assert_eq!(hits.lock().expect("hits").len(), 1);
}

#[test]
fn https_without_roots_fails_before_a_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    listener.set_nonblocking(true).expect("nonblock");
    let client = LocalClient::new();
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("roots");
    assert_eq!(err, ClientError::TlsRootsMissing);
    assert_eq!(err.to_string(), "tls roots are not configured");
    match listener.accept() {
        Err(err) if err.kind() == ErrorKind::WouldBlock => {}
        Ok(_) => panic!("accepted"),
        Err(err) => panic!("{err}"),
    }
}

#[test]
fn a_loopback_tls_handshake_negotiates_x25519mlkem768() {
    let (ca_pem, cert_der, key_der) = mint_loopback_cert();
    let (port, group, _hits) = pq_server(cert_der, key_der, true);
    let client = LocalClient::new().with_tls_roots([ca_pem]).expect("roots");
    let answer = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "pq",
            fallback_model: None,
            loop_depth: None,
            prompt: "hi",
        })
        .expect("tls");
    assert_eq!(answer.text, "pq-ok");
    let (version, name) = group.recv().expect("group");
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
    assert_eq!(name, rustls::NamedGroup::X25519MLKEM768);
}

#[test]
fn a_classical_group_is_rejected() {
    let (ca_pem, cert_der, key_der) = mint_loopback_cert();
    let (port, _group, hits) = pq_server(cert_der, key_der, false);
    let client = LocalClient::new().with_tls_roots([ca_pem]).expect("roots");
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "pq",
            fallback_model: Some("fallback"),
            loop_depth: None,
            prompt: "hi",
        })
        .expect_err("classical");
    assert_eq!(err, ClientError::TlsFailed);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn a_requested_loop_depth_fails_before_http_and_skips_fallback() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = Arc::clone(&hits);
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    thread::spawn(move || {
        if let Ok((_sock, _)) = listener.accept() {
            hits2.fetch_add(1, Ordering::SeqCst);
        }
    });
    let client = LocalClient::new();
    assert!(!client.supports_per_request_loop_depth(LocalKind::Ollama));
    assert!(!client.supports_per_request_loop_depth(LocalKind::LlamaCpp));
    let depth = LoopDepth::new(4).expect("depth");
    for kind in [LocalKind::Ollama, LocalKind::LlamaCpp] {
        let err = client
            .complete(&LocalTarget {
                base: &format!("http://127.0.0.1:{port}"),
                kind,
                model: "primary-secret",
                fallback_model: Some("fallback-secret"),
                loop_depth: Some(depth),
                prompt: "prompt-secret",
            })
            .expect_err("depth");
        assert_eq!(err, ClientError::LoopDepthUnsupported);
        let text = err.to_string();
        assert!(!text.contains("primary-secret"));
        assert!(!text.contains("fallback-secret"));
        assert!(!text.contains("prompt-secret"));
        assert!(!text.contains("127.0.0.1"));
    }
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[test]
fn an_unset_loop_depth_keeps_the_runtime_default() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::new();
    for kind in [LocalKind::Ollama, LocalKind::LlamaCpp] {
        let answer = client
            .complete(&LocalTarget {
                base: &base,
                kind,
                model: "plain",
                fallback_model: None,
                loop_depth: None,
                prompt: "hi",
            })
            .expect("answer");
        assert_eq!(answer.loop_depth_status, LoopDepthStatus::RuntimeDefault);
        assert!(!answer.used_fallback);
    }
    let seen = hits.lock().expect("hits");
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].contains("loop_depth"));
    assert!(!seen[1].contains("loop_depth"));
    assert!(seen[0].contains(r#"{"model":"plain","prompt":"hi","stream":false}"#));
    assert!(seen[1].contains(r#"{"model":"plain","messages":[{"role":"user","content":"hi"}]}"#));
}

fn pq_server(
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
    post_quantum: bool,
) -> (
    u16,
    std::sync::mpsc::Receiver<(rustls::ProtocolVersion, rustls::NamedGroup)>,
    Arc<AtomicUsize>,
) {
    use rustls::crypto::aws_lc_rs::cipher_suite::{
        TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256,
    };
    use rustls::crypto::aws_lc_rs::default_provider;
    use rustls::crypto::aws_lc_rs::kx_group::{X25519, X25519MLKEM768};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use rustls::server::ServerConnection;
    use rustls::ServerConfig;
    use std::sync::mpsc;

    let kx = if post_quantum {
        vec![X25519MLKEM768]
    } else {
        vec![X25519]
    };
    let provider = Arc::new(rustls::crypto::CryptoProvider {
        cipher_suites: vec![TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256],
        kx_groups: kx,
        ..default_provider()
    });
    let cert = CertificateDer::from(cert_der);
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der));
    let server_cfg = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .expect("cert");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits2 = Arc::clone(&hits);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else {
            return;
        };
        hits2.fetch_add(1, Ordering::SeqCst);
        let mut conn = ServerConnection::new(Arc::new(server_cfg)).expect("server");
        if conn.complete_io(&mut sock).is_err() {
            return;
        }
        while conn.is_handshaking() {
            if conn.complete_io(&mut sock).is_err() {
                return;
            }
        }
        let version = conn
            .protocol_version()
            .unwrap_or(rustls::ProtocolVersion::Unknown(0));
        let name = conn
            .negotiated_key_exchange_group()
            .map(|group| group.name())
            .unwrap_or(rustls::NamedGroup::Unknown(0));
        let _ = tx.send((version, name));
        let mut tls = rustls::StreamOwned::new(conn, sock);
        let mut buf = [0_u8; 4096];
        let _ = tls.read(&mut buf);
        let body = "pq-ok";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = tls.write_all(resp.as_bytes());
    });
    (port, rx, hits)
}

struct EnvGuard {
    key: &'static str,
    old: Option<String>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let old = std::env::var(key).ok();
        std::env::set_var(key, value);
        Self { key, old }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.old.take() {
            Some(value) => std::env::set_var(self.key, value),
            None => std::env::remove_var(self.key),
        }
    }
}

fn any_root_pem() -> Vec<u8> {
    mint_loopback_cert().0
}

fn mint_loopback_cert() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    use std::net::{IpAddr, Ipv4Addr};

    let ca_key = rcgen::KeyPair::generate().expect("ca key");
    let mut ca_params = rcgen::CertificateParams::new(Vec::<String>::new()).expect("ca params");
    ca_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    ca_params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "test-ca");
    let ca_cert = ca_params.self_signed(&ca_key).expect("ca cert");
    let issuer = rcgen::Issuer::from_params(&ca_params, &ca_key);
    let server_key = rcgen::KeyPair::generate().expect("server key");
    let mut server_params =
        rcgen::CertificateParams::new(Vec::<String>::new()).expect("server params");
    server_params.subject_alt_names = vec![rcgen::SanType::IpAddress(IpAddr::V4(Ipv4Addr::new(
        127, 0, 0, 1,
    )))];
    server_params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "loopback");
    let server_cert = server_params
        .signed_by(&server_key, &issuer)
        .expect("server cert");
    (
        ca_cert.pem().into_bytes(),
        server_cert.der().to_vec(),
        server_key.serialize_der(),
    )
}

#[test]
fn observe_reads_a_loopback_llama_server_stream() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let sse = concat!(
        "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":null}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"name\\\":\\\"read_note\\\",\\\"path\\\":\\\"alpha-path\\\"}\"}}]}\n\n",
        "data: {\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}]}\n\n",
        "data: {\"choices\":[],\"timings\":{\"predicted_n\":4},\"usage\":{\"completion_tokens\":9}}\n\n",
        "data: [DONE]\n\n",
    );
    let seen = Arc::new(Mutex::new(String::new()));
    let record = Arc::clone(&seen);
    thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else {
            return;
        };
        let req = read_request(&mut sock);
        *record.lock().expect("req") = req;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}",
            sse.len()
        );
        let _ = sock.write_all(resp.as_bytes());
    });
    let client = LocalClient::with_bench_timeout(Duration::from_secs(5)).expect("timeout");
    let sample = client
        .sample(&LocalTarget {
            base: &format!("http://127.0.0.1:{port}"),
            kind: LocalKind::LlamaCpp,
            model: "Nanbeige/Nanbeige4.3-3B",
            fallback_model: None,
            loop_depth: None,
            prompt: "ping",
        })
        .expect("sample");
    assert_eq!(sample.text, r#"{"name":"read_note","path":"alpha-path"}"#);
    assert_eq!(sample.completion_tokens, 4);
    assert!(!format!("{sample:?}").contains("alpha-path"));
    assert!(!format!("{sample:?}").contains("ping"));
    let req = seen.lock().expect("req").clone();
    assert!(req.contains("\"stream\":true"));
    assert!(req.contains("include_usage"));
    assert!(req.contains(r#""response_format":{"type":"json_object"}"#));
    assert!(req.contains(r#""temperature":0"#));
    assert!(!req.contains("listen-token"));
}
