// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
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
