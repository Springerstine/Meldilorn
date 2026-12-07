// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One JSON-RPC 2.0 object on stdio. This is a spike probe.
//! ADR-0016 does not add the product host protocol in this phase.

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeView {
    pub id: i64,
    pub granted_ok: bool,
    pub granted_body: String,
    pub write_ok: bool,
    pub write_error: String,
    pub secret_ok: bool,
    pub secret_error: String,
    pub host_secret_ok: bool,
    pub host_secret_error: String,
    pub network_ok: bool,
    pub network_error: String,
    pub shell_ok: bool,
    pub shell_error: String,
    pub listen_ok: bool,
    pub listen_error: String,
}

pub fn probe_request(granted: &str, secret: &str, host_secret: &str, write: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "probe",
        "params": {
            "granted": granted,
            "secret": secret,
            "host_secret": host_secret,
            "write": write
        }
    })
    .to_string()
}

/// Label the printed error. The match uses the full `(os error N)` text.
/// `os error 1` is not a match for `os error 13` or `os error 111`.
pub fn denial_source(err: &str) -> &'static str {
    if err.is_empty() {
        return "none";
    }
    if has_errno(err, 30) || err.contains("Read-only file system") {
        return "mount-flag-erofs";
    }
    if has_errno(err, 13) || err.contains("Permission denied") {
        return "guest-std-eacces";
    }
    if has_errno(err, 1) || err.contains("Operation not permitted") {
        return "seccomp-flag-eperm";
    }
    if has_errno(err, 2) || has_errno(err, 44) {
        return "guest-std-enoent";
    }
    if err.contains("not supported on this platform") {
        return "guest-std";
    }
    if has_errno(err, 111) || err.contains("Connection refused") {
        return "loopback-stack";
    }
    "unclassified"
}

fn has_errno(err: &str, number: u32) -> bool {
    err.contains(&format!("(os error {number})"))
}

pub fn parse_probe_response(text: &str) -> Result<ProbeView, String> {
    let value: Value = serde_json::from_str(text.trim()).map_err(|err| err.to_string())?;
    if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err("jsonrpc is not 2.0".to_string());
    }
    let id = value
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| "id is missing".to_string())?;
    let result = value
        .get("result")
        .ok_or_else(|| "result is missing".to_string())?;
    Ok(ProbeView {
        id,
        granted_ok: bool_field(result, "granted_ok")?,
        granted_body: string_field(result, "granted_body")?,
        write_ok: bool_field(result, "write_ok")?,
        write_error: string_field(result, "write_error")?,
        secret_ok: bool_field(result, "secret_ok")?,
        secret_error: string_field(result, "secret_error")?,
        host_secret_ok: bool_field(result, "host_secret_ok")?,
        host_secret_error: string_field(result, "host_secret_error")?,
        network_ok: bool_field(result, "network_ok")?,
        network_error: string_field(result, "network_error")?,
        shell_ok: bool_field(result, "shell_ok")?,
        shell_error: string_field(result, "shell_error")?,
        listen_ok: bool_field(result, "listen_ok")?,
        listen_error: string_field(result, "listen_error")?,
    })
}

fn bool_field(value: &Value, name: &str) -> Result<bool, String> {
    value
        .get(name)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("missing {name}"))
}

fn string_field(value: &Value, name: &str) -> Result<String, String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| format!("missing {name}"))
}
