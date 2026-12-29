// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 over stdio. Framing is newline-delimited JSON.
//! One object occupies one line. Wave 0 freezes the parser contract.
//! W-B fills the live host. This module does not open a socket.

use std::time::Duration;

/// One JSON-RPC line may hold this many bytes. Matches the tool output cap.
pub const JSONRPC_LINE_MAX: usize = 4096;

/// One module call may wait this long. Matches the S3 container host kill.
pub const MODULE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcError {
    Empty,
    TooLong,
    NotObject,
    BadVersion,
}

/// Accept one newline-delimited JSON-RPC 2.0 object. Wave 0 checks the frame.
pub fn parse_line(line: &str) -> Result<&str, JsonRpcError> {
    let trimmed = line.strip_suffix('\n').unwrap_or(line);
    if trimmed.is_empty() {
        return Err(JsonRpcError::Empty);
    }
    if trimmed.len() > JSONRPC_LINE_MAX {
        return Err(JsonRpcError::TooLong);
    }
    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err(JsonRpcError::NotObject);
    }
    let bytes = trimmed.as_bytes();
    if bytes.first() != Some(&b'{') || bytes.last() != Some(&b'}') {
        return Err(JsonRpcError::NotObject);
    }
    if !trimmed.contains("\"jsonrpc\"") || !trimmed.contains("\"2.0\"") {
        return Err(JsonRpcError::BadVersion);
    }
    Ok(trimmed)
}

/// Parse untrusted module output. Wave 0 uses the same frame check.
pub fn parse_untrusted_output(line: &str) -> Result<&str, JsonRpcError> {
    parse_line(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_object_per_line_passes() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\"}\n";
        assert_eq!(
            parse_line(line).expect("line"),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\"}"
        );
    }

    #[test]
    fn a_second_line_fails_closed() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1}\n{\"jsonrpc\":\"2.0\",\"id\":2}\n";
        assert_eq!(parse_line(line), Err(JsonRpcError::NotObject));
    }

    #[test]
    fn a_long_line_fails_closed() {
        let mut line = String::from("{\"jsonrpc\":\"2.0\",\"pad\":\"");
        line.push_str(&"a".repeat(JSONRPC_LINE_MAX));
        line.push_str("\"}");
        assert_eq!(parse_untrusted_output(&line), Err(JsonRpcError::TooLong));
    }
}
