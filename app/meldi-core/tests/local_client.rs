// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use meldi_core::{ClientError, LocalClient, LocalKind, LocalTarget};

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
            prompt: "hi",
        })
        .expect("fallback");
    assert!(answer.used_fallback);
    assert_eq!(answer.text, "local-ok");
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
    let client = LocalClient::new();
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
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
    let client = LocalClient::with_timeout(Duration::from_millis(200));
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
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
    let client = LocalClient::new();
    let err = client
        .complete(&LocalTarget {
            base: &format!("https://127.0.0.1:{port}"),
            kind: LocalKind::Ollama,
            model: "primary",
            fallback_model: Some("fallback"),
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
    let old_all = std::env::var("ALL_PROXY").ok();
    let old_http = std::env::var("HTTP_PROXY").ok();
    let old_https = std::env::var("HTTPS_PROXY").ok();
    std::env::set_var("ALL_PROXY", "http://127.0.0.1:1");
    std::env::set_var("HTTP_PROXY", "http://127.0.0.1:1");
    std::env::set_var("HTTPS_PROXY", "http://127.0.0.1:1");
    let client = LocalClient::new();
    restore_env("ALL_PROXY", old_all);
    restore_env("HTTP_PROXY", old_http);
    restore_env("HTTPS_PROXY", old_https);
    let answer = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "proxy-ok",
            fallback_model: None,
            prompt: "hi",
        })
        .expect("direct");
    assert_eq!(answer.text, "local-ok");
    assert_eq!(hits.lock().expect("hits").len(), 1);
}

#[test]
fn a_large_body_is_an_error() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let base = serve(Arc::clone(&hits));
    let client = LocalClient::with_body_limit(4);
    let err = client
        .complete(&LocalTarget {
            base: &base,
            kind: LocalKind::Ollama,
            model: "big",
            fallback_model: Some("also-big"),
            prompt: "hi",
        })
        .expect_err("big");
    assert_eq!(err, ClientError::BodyTooLarge);
    assert_eq!(hits.lock().expect("hits").len(), 1);
}

fn restore_env(key: &str, old: Option<String>) {
    match old {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
}
