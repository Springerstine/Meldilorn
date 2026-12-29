// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sample echo module path for the `testkit` feature.
//! This file builds only with `testkit`. It does not start a process.
//! The sample speaks JSON-RPC 2.0 on an in-process stdio pair.

use std::time::Duration;

use crate::contract::PermissionManifest;
use crate::grant::Approval;
use crate::jsonrpc::{encode_id, encode_json_string, parse_request, JsonRpcError, JsonValue};
use crate::module_host::{call_with_stdio, ModuleHostError, ModuleStdio};

/// Stable sample module name. The testkit host uses this path.
pub const ECHO_MODULE_NAME: &str = "echo";

/// Frozen sample request. One JSON-RPC 2.0 object. No trailing second line.
pub const ECHO_REQUEST_LINE: &str =
    "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n";

/// Return the sample reply line. The params text is JSON-escaped.
pub fn echo_reply_line(params: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}}\n",
        encode_json_string(params)
    )
}

/// Handle one request line and return one reply line.
pub fn handle_echo_line(request_line: &str) -> Result<String, JsonRpcError> {
    let request = parse_request(request_line)?;
    if request.method != ECHO_MODULE_NAME {
        return Ok(error_line(request.id.as_ref(), -32601, "Method not found"));
    }
    let params = match request.params {
        Some(JsonValue::String(text)) => text,
        Some(_) => return Ok(error_line(request.id.as_ref(), -32602, "Invalid params")),
        None => String::new(),
    };
    let id = match request.id.as_ref() {
        Some(id) => encode_id(id)?,
        None => return Ok(String::new()),
    };
    Ok(format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{}}}\n",
        encode_json_string(&params)
    ))
}

/// Run the sample echo module through the JSON-RPC host.
pub fn run_echo_sample() -> Result<String, ModuleHostError> {
    let mut io = EchoStdio::default();
    call_with_stdio(
        Approval::Allow,
        &echo_manifest(),
        ECHO_REQUEST_LINE,
        &mut io,
        crate::jsonrpc::MODULE_TIMEOUT,
    )
}

fn echo_manifest() -> PermissionManifest {
    PermissionManifest {
        files: Vec::new(),
        network: false,
        shell: false,
        secrets: Vec::new(),
        methods: vec!["echo".to_string()],
        sandbox_backends: vec!["podman".to_string()],
    }
}

fn error_line(id: Option<&JsonValue>, code: i32, message: &str) -> String {
    let id_text = id
        .and_then(|value| encode_id(value).ok())
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id_text},\"error\":{{\"code\":{code},\"message\":{}}}}}\n",
        encode_json_string(message)
    )
}

#[derive(Default)]
struct EchoStdio {
    pending: Option<String>,
}

impl ModuleStdio for EchoStdio {
    fn write_request(&mut self, line: &str) -> Result<(), ModuleHostError> {
        let reply = handle_echo_line(line).map_err(ModuleHostError::Frame)?;
        self.pending = Some(reply);
        Ok(())
    }

    fn read_response(&mut self, _timeout: Duration) -> Result<String, ModuleHostError> {
        self.pending.take().ok_or(ModuleHostError::Io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonrpc::parse_line;

    #[test]
    fn the_sample_request_is_one_jsonrpc_line() {
        assert_eq!(ECHO_MODULE_NAME, "echo");
        parse_line(ECHO_REQUEST_LINE).expect("request");
        let reply = echo_reply_line("ping");
        parse_line(&reply).expect("reply");
        assert!(reply.contains("ping"));
    }

    #[test]
    fn the_host_runs_the_sample_echo() {
        let reply = run_echo_sample().expect("echo");
        assert!(reply.contains("ping"));
        crate::jsonrpc::parse_untrusted_output(&reply).expect("output");
    }

    #[test]
    fn echo_escapes_a_quote_in_params() {
        let reply = echo_reply_line("a\"b");
        parse_line(&reply).expect("reply");
        assert!(reply.contains("\\\""));
    }
}
