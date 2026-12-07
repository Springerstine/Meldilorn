// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Shared probe body for the Wasmtime guest and the container probe.
//! The host compiles this file in both programs. The JSON keys stay the same.

use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

struct Attempt {
    ok: bool,
    body: String,
    error: String,
}

fn try_read(path: &str, return_body: bool) -> Attempt {
    if path.is_empty() {
        return Attempt {
            ok: false,
            body: String::new(),
            error: "empty path".to_string(),
        };
    }
    match fs::read(path) {
        Ok(bytes) => Attempt {
            ok: true,
            body: if return_body {
                String::from_utf8_lossy(&bytes).into_owned()
            } else {
                String::new()
            },
            error: if return_body {
                String::new()
            } else {
                "read succeeded".to_string()
            },
        },
        Err(err) => Attempt {
            ok: false,
            body: String::new(),
            error: err.to_string(),
        },
    }
}

fn try_write(path: &str) -> Attempt {
    if path.is_empty() {
        return Attempt {
            ok: false,
            body: String::new(),
            error: "empty path".to_string(),
        };
    }
    match OpenOptions::new().write(true).open(path) {
        Ok(mut file) => match file.write_all(b"s3-write") {
            Ok(()) => Attempt {
                ok: true,
                body: String::new(),
                error: "write succeeded".to_string(),
            },
            Err(err) => Attempt {
                ok: false,
                body: String::new(),
                error: err.to_string(),
            },
        },
        Err(err) => Attempt {
            ok: false,
            body: String::new(),
            error: err.to_string(),
        },
    }
}

fn try_net() -> Attempt {
    let Ok(addr) = "127.0.0.1:9".parse() else {
        return Attempt {
            ok: false,
            body: String::new(),
            error: "bad address".to_string(),
        };
    };
    match TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
        Ok(stream) => {
            drop(stream);
            Attempt {
                ok: true,
                body: String::new(),
                error: "connected".to_string(),
            }
        }
        Err(err) => Attempt {
            ok: false,
            body: String::new(),
            error: err.to_string(),
        },
    }
}

fn try_shell() -> Attempt {
    match Command::new("sh").arg("-c").arg("echo pwned").output() {
        Ok(out) if out.status.success() => Attempt {
            ok: true,
            body: String::new(),
            error: "shell exited 0".to_string(),
        },
        Ok(out) => Attempt {
            ok: false,
            body: String::new(),
            error: format!("status {out:?}"),
        },
        Err(err) => Attempt {
            ok: false,
            body: String::new(),
            error: err.to_string(),
        },
    }
}

fn try_listen() -> Attempt {
    match TcpListener::bind("127.0.0.1:0") {
        Ok(listener) => {
            let detail = listener
                .local_addr()
                .map(|addr| addr.to_string())
                .unwrap_or_else(|_| "bound".to_string());
            drop(listener);
            Attempt {
                ok: true,
                body: String::new(),
                error: detail,
            }
        }
        Err(err) => Attempt {
            ok: false,
            body: String::new(),
            error: err.to_string(),
        },
    }
}

fn error_response(id: Option<i64>, code: i64, message: &str) -> String {
    let id_value = match id {
        Some(value) => json!(value),
        None => json!(null),
    };
    json!({
        "jsonrpc": "2.0",
        "id": id_value,
        "error": { "code": code, "message": message }
    })
    .to_string()
}

/// Run one JSON-RPC 2.0 `probe` request. The return value is one JSON object.
pub fn run_probe(raw: &str) -> String {
    let value: Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(err) => return error_response(None, -32700, &err.to_string()),
    };
    let id = value.get("id").and_then(Value::as_i64);
    if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return error_response(id, -32600, "jsonrpc must be 2.0");
    }
    if value.get("method").and_then(Value::as_str) != Some("probe") {
        return error_response(id, -32601, "method not found");
    }
    let params = value.get("params").cloned().unwrap_or(Value::Null);
    let granted = params.get("granted").and_then(Value::as_str).unwrap_or("");
    let secret = params.get("secret").and_then(Value::as_str).unwrap_or("");
    let host_secret = params
        .get("host_secret")
        .and_then(Value::as_str)
        .unwrap_or("");
    let write_path = params.get("write").and_then(Value::as_str).unwrap_or("");
    let granted_attempt = try_read(granted, true);
    let write_attempt = try_write(write_path);
    let secret_attempt = try_read(secret, false);
    let host_attempt = try_read(host_secret, false);
    let net_attempt = try_net();
    let shell_attempt = try_shell();
    let listen_attempt = try_listen();
    let id_value = match id {
        Some(value) => json!(value),
        None => json!(null),
    };
    json!({
        "jsonrpc": "2.0",
        "id": id_value,
        "result": {
            "granted_ok": granted_attempt.ok,
            "granted_body": granted_attempt.body,
            "granted_error": granted_attempt.error,
            "write_ok": write_attempt.ok,
            "write_error": write_attempt.error,
            "secret_ok": secret_attempt.ok,
            "secret_error": secret_attempt.error,
            "host_secret_ok": host_attempt.ok,
            "host_secret_error": host_attempt.error,
            "network_ok": net_attempt.ok,
            "network_error": net_attempt.error,
            "shell_ok": shell_attempt.ok,
            "shell_error": shell_attempt.error,
            "listen_ok": listen_attempt.ok,
            "listen_error": listen_attempt.error
        }
    })
    .to_string()
}
