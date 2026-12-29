// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 over stdio. Framing is newline-delimited JSON.
//! One object occupies one line. The host treats module output as data.
//! This module does not open a socket.

use std::time::Duration;

/// One JSON-RPC line may hold this many bytes. Matches the tool output cap.
pub const JSONRPC_LINE_MAX: usize = 4096;

/// One module call may wait this long. Matches the S3 container host kill.
pub const MODULE_TIMEOUT: Duration = Duration::from_secs(30);

const MAX_JSON_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcError {
    Empty,
    TooLong,
    NotObject,
    BadVersion,
    BadJson,
    NotRequest,
    NotResponse,
    DuplicateKey,
    BadId,
    ControlChar,
}

/// One JSON value. The parser rejects duplicate keys and a depth past 32.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

/// One JSON-RPC 2.0 request. A missing id is a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JsonRpcRequest {
    pub id: Option<JsonValue>,
    pub method: String,
    pub params: Option<JsonValue>,
}

/// One JSON-RPC 2.0 response. It holds a result or an error, not both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JsonRpcResponse {
    pub id: JsonValue,
    pub result: Option<JsonValue>,
    pub error: Option<JsonValue>,
}

/// Accept one newline-delimited JSON-RPC 2.0 object. Wave 0 checks the frame.
pub fn parse_line(line: &str) -> Result<&str, JsonRpcError> {
    let trimmed = frame_body(line)?;
    parse_object(trimmed)?;
    Ok(trimmed)
}

/// Parse untrusted module output. The object must be a JSON-RPC response.
pub fn parse_untrusted_output(line: &str) -> Result<&str, JsonRpcError> {
    let trimmed = parse_line(line)?;
    parse_response(line)?;
    Ok(trimmed)
}

/// Method name from one request line.
pub fn request_method(line: &str) -> Result<String, JsonRpcError> {
    Ok(parse_request(line)?.method)
}

/// String params from one request. Missing params is empty. Other shapes fail.
pub fn request_params_text(line: &str) -> Result<String, JsonRpcError> {
    match parse_request(line)?.params {
        None => Ok(String::new()),
        Some(JsonValue::String(text)) => Ok(text),
        Some(_) => Err(JsonRpcError::NotRequest),
    }
}

/// Goal and published flag from one `math.start` request.
/// A string param is the goal. An object may set `published_or_relied_on`.
pub fn request_math_start(line: &str) -> Result<(String, bool), JsonRpcError> {
    match parse_request(line)?.params {
        Some(JsonValue::String(text)) if !text.is_empty() => Ok((text, false)),
        Some(JsonValue::Object(_)) => {
            let params = parse_request(line)?
                .params
                .ok_or(JsonRpcError::NotRequest)?;
            let goal = match object_field(&params, "goal")? {
                Some(JsonValue::String(text)) if !text.is_empty() => text.clone(),
                _ => return Err(JsonRpcError::NotRequest),
            };
            let published = match object_field(&params, "published_or_relied_on")? {
                None => false,
                Some(JsonValue::Bool(flag)) => *flag,
                Some(_) => return Err(JsonRpcError::NotRequest),
            };
            Ok((goal, published))
        }
        _ => Err(JsonRpcError::NotRequest),
    }
}

/// Encoded response id.
pub fn response_id_text(line: &str) -> Result<String, JsonRpcError> {
    encode_id(&parse_response(line)?.id)
}

/// Encoded request id. A notification has no id.
pub fn request_id_text(line: &str) -> Result<Option<String>, JsonRpcError> {
    match parse_request(line)?.id {
        None => Ok(None),
        Some(id) => Ok(Some(encode_id(&id)?)),
    }
}

/// String result from one response line.
pub fn response_result_text(line: &str) -> Result<String, JsonRpcError> {
    parse_untrusted_output(line)?;
    match parse_response(line)?.result {
        Some(JsonValue::String(text)) => Ok(text),
        _ => Err(JsonRpcError::NotResponse),
    }
}

/// Parse one request object from a framed line.
pub(crate) fn parse_request(line: &str) -> Result<JsonRpcRequest, JsonRpcError> {
    let trimmed = parse_line(line)?;
    let value = parse_object(trimmed)?;
    request_from_value(&value)
}

/// Parse one response object from a framed line.
pub(crate) fn parse_response(line: &str) -> Result<JsonRpcResponse, JsonRpcError> {
    let trimmed = frame_body(line)?;
    let value = parse_object(trimmed)?;
    response_from_value(&value)
}

/// One inbound module line. The module can send a response or a host request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ModuleLine {
    Request(JsonRpcRequest),
    Response(JsonRpcResponse),
}

/// Parse one module line as a request or a response. A mixed object fails closed.
pub(crate) fn parse_module_line(line: &str) -> Result<ModuleLine, JsonRpcError> {
    let trimmed = parse_line(line)?;
    let value = parse_object(trimmed)?;
    let fields = object_fields(&value)?;
    if field(fields, "method").is_some() {
        Ok(ModuleLine::Request(request_from_value(&value)?))
    } else {
        Ok(ModuleLine::Response(response_from_value(&value)?))
    }
}

/// Read one object field. The parser already rejected duplicate keys.
pub(crate) fn object_field<'a>(
    value: &'a JsonValue,
    key: &str,
) -> Result<Option<&'a JsonValue>, JsonRpcError> {
    Ok(field(object_fields(value)?, key))
}

/// Encode one JSON string, including the quotes.
pub fn encode_json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Encode a request id for a reply line.
pub(crate) fn encode_id(id: &JsonValue) -> Result<String, JsonRpcError> {
    match id {
        JsonValue::Null => Ok("null".to_string()),
        JsonValue::Number(text) => Ok(text.clone()),
        JsonValue::String(text) => Ok(encode_json_string(text)),
        _ => Err(JsonRpcError::BadId),
    }
}

fn frame_body(line: &str) -> Result<&str, JsonRpcError> {
    let Some(trimmed) = line.strip_suffix('\n') else {
        return Err(JsonRpcError::NotObject);
    };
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
    Ok(trimmed)
}

fn parse_object(text: &str) -> Result<JsonValue, JsonRpcError> {
    let mut parser = Parser {
        text,
        index: 0,
        depth: 0,
    };
    parser.skip_ws();
    if parser.done() {
        return Err(JsonRpcError::BadJson);
    }
    let value = parser.parse_value()?;
    parser.skip_ws();
    if !parser.done() {
        return Err(JsonRpcError::BadJson);
    }
    match value {
        JsonValue::Object(_) => {
            check_version(&value)?;
            Ok(value)
        }
        _ => Err(JsonRpcError::NotObject),
    }
}

fn check_version(value: &JsonValue) -> Result<(), JsonRpcError> {
    let fields = object_fields(value)?;
    match field(fields, "jsonrpc") {
        Some(JsonValue::String(version)) if version == "2.0" => Ok(()),
        Some(_) => Err(JsonRpcError::BadVersion),
        None => Err(JsonRpcError::BadVersion),
    }
}

fn request_from_value(value: &JsonValue) -> Result<JsonRpcRequest, JsonRpcError> {
    let fields = object_fields(value)?;
    if field(fields, "result").is_some() || field(fields, "error").is_some() {
        return Err(JsonRpcError::NotRequest);
    }
    let method = match field(fields, "method") {
        Some(JsonValue::String(method)) if !method.is_empty() => method.clone(),
        _ => return Err(JsonRpcError::NotRequest),
    };
    let id = match field(fields, "id") {
        None => None,
        Some(id) => {
            check_id(id)?;
            Some(id.clone())
        }
    };
    let params = field(fields, "params").cloned();
    if let Some(params) = &params {
        match params {
            JsonValue::Array(_) | JsonValue::Object(_) => {}
            JsonValue::String(_) => {}
            _ => return Err(JsonRpcError::NotRequest),
        }
    }
    Ok(JsonRpcRequest { id, method, params })
}

fn response_from_value(value: &JsonValue) -> Result<JsonRpcResponse, JsonRpcError> {
    let fields = object_fields(value)?;
    if field(fields, "method").is_some() {
        return Err(JsonRpcError::NotResponse);
    }
    let id = field(fields, "id").ok_or(JsonRpcError::NotResponse)?;
    check_id(id)?;
    let result = field(fields, "result").cloned();
    let error = field(fields, "error").cloned();
    match (&result, &error) {
        (Some(_), None) => {}
        (None, Some(error)) => check_error(error)?,
        _ => return Err(JsonRpcError::NotResponse),
    }
    reject_untrusted_strings(value)?;
    Ok(JsonRpcResponse {
        id: id.clone(),
        result,
        error,
    })
}

fn check_id(id: &JsonValue) -> Result<(), JsonRpcError> {
    match id {
        JsonValue::Null | JsonValue::Number(_) | JsonValue::String(_) => Ok(()),
        _ => Err(JsonRpcError::BadId),
    }
}

fn check_error(error: &JsonValue) -> Result<(), JsonRpcError> {
    let fields = object_fields(error).map_err(|_| JsonRpcError::NotResponse)?;
    match field(fields, "code") {
        Some(JsonValue::Number(_)) => {}
        _ => return Err(JsonRpcError::NotResponse),
    }
    match field(fields, "message") {
        Some(JsonValue::String(_)) => Ok(()),
        _ => Err(JsonRpcError::NotResponse),
    }
}

fn reject_untrusted_strings(value: &JsonValue) -> Result<(), JsonRpcError> {
    match value {
        JsonValue::String(text) => {
            if text.chars().any(is_untrusted_char) {
                Err(JsonRpcError::ControlChar)
            } else {
                Ok(())
            }
        }
        JsonValue::Array(items) => {
            for item in items {
                reject_untrusted_strings(item)?;
            }
            Ok(())
        }
        JsonValue::Object(fields) => {
            for (key, item) in fields {
                if key.chars().any(is_untrusted_char) {
                    return Err(JsonRpcError::ControlChar);
                }
                reject_untrusted_strings(item)?;
            }
            Ok(())
        }
        JsonValue::Null | JsonValue::Bool(_) | JsonValue::Number(_) => Ok(()),
    }
}

fn is_untrusted_char(ch: char) -> bool {
    ch.is_control()
        || ch == '\u{2028}'
        || ch == '\u{2029}'
        || matches!(
            ch,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

fn object_fields(value: &JsonValue) -> Result<&[(String, JsonValue)], JsonRpcError> {
    match value {
        JsonValue::Object(fields) => Ok(fields),
        _ => Err(JsonRpcError::NotObject),
    }
}

fn field<'a>(fields: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

struct Parser<'a> {
    text: &'a str,
    index: usize,
    depth: usize,
}

impl Parser<'_> {
    fn done(&self) -> bool {
        self.index >= self.text.len()
    }

    fn skip_ws(&mut self) {
        while let Some(byte) = self.peek() {
            if byte == b' ' || byte == b'\t' {
                self.index += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.index).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            _ => Err(JsonRpcError::BadJson),
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.enter()?;
        self.index += 1;
        self.skip_ws();
        let mut fields = Vec::new();
        if self.peek() == Some(b'}') {
            self.index += 1;
            self.depth -= 1;
            return Ok(JsonValue::Object(fields));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(JsonRpcError::BadJson);
            }
            let key = self.parse_string()?;
            if fields.iter().any(|(name, _)| name == &key) {
                return Err(JsonRpcError::DuplicateKey);
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(JsonRpcError::BadJson);
            }
            self.index += 1;
            let value = self.parse_value()?;
            fields.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                }
                Some(b'}') => {
                    self.index += 1;
                    self.depth -= 1;
                    return Ok(JsonValue::Object(fields));
                }
                _ => return Err(JsonRpcError::BadJson),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, JsonRpcError> {
        self.enter()?;
        self.index += 1;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.index += 1;
            self.depth -= 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                }
                Some(b']') => {
                    self.index += 1;
                    self.depth -= 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(JsonRpcError::BadJson),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonRpcError> {
        self.index += 1;
        let mut out = String::new();
        while let Some(ch) = self.next_char() {
            match ch {
                '"' => return Ok(out),
                '\\' => out.push(self.parse_escape()?),
                control if (control as u32) < 0x20 => return Err(JsonRpcError::BadJson),
                other => out.push(other),
            }
        }
        Err(JsonRpcError::BadJson)
    }

    fn parse_escape(&mut self) -> Result<char, JsonRpcError> {
        match self.next_char() {
            Some('"') => Ok('"'),
            Some('\\') => Ok('\\'),
            Some('/') => Ok('/'),
            Some('b') => Ok('\u{08}'),
            Some('f') => Ok('\u{0C}'),
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('u') => self.parse_hex_escape(),
            _ => Err(JsonRpcError::BadJson),
        }
    }

    fn parse_hex_escape(&mut self) -> Result<char, JsonRpcError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = self.next_char().ok_or(JsonRpcError::BadJson)?;
            let hex = digit.to_digit(16).ok_or(JsonRpcError::BadJson)?;
            value = (value << 4) | hex;
        }
        char::from_u32(value).ok_or(JsonRpcError::BadJson)
    }

    fn parse_number(&mut self) -> Result<JsonValue, JsonRpcError> {
        let start = self.index;
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.index += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(JsonRpcError::BadJson);
                }
            }
            Some(b'1'..=b'9') => {
                self.index += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.index += 1;
                }
            }
            _ => return Err(JsonRpcError::BadJson),
        }
        if self.peek() == Some(b'.') {
            self.index += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonRpcError::BadJson);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.index += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonRpcError::BadJson);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        Ok(JsonValue::Number(self.text[start..self.index].to_string()))
    }

    fn parse_literal(
        &mut self,
        literal: &str,
        value: JsonValue,
    ) -> Result<JsonValue, JsonRpcError> {
        if self.text[self.index..].starts_with(literal) {
            self.index += literal.len();
            Ok(value)
        } else {
            Err(JsonRpcError::BadJson)
        }
    }

    fn enter(&mut self) -> Result<(), JsonRpcError> {
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            Err(JsonRpcError::BadJson)
        } else {
            Ok(())
        }
    }

    fn next_char(&mut self) -> Option<char> {
        let rest = self.text.get(self.index..)?;
        let ch = rest.chars().next()?;
        self.index += ch.len_utf8();
        Some(ch)
    }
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
        line.push_str("\"}\n");
        assert_eq!(parse_untrusted_output(&line), Err(JsonRpcError::TooLong));
    }

    #[test]
    fn a_request_is_not_untrusted_output() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n";
        assert_eq!(parse_untrusted_output(line), Err(JsonRpcError::NotResponse));
        parse_request(line).expect("request");
        match parse_module_line(line).expect("module line") {
            ModuleLine::Request(request) => assert_eq!(request.method, "echo"),
            ModuleLine::Response(_) => panic!("response"),
        }
    }

    #[test]
    fn request_helpers_read_method_params_and_id() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"math.start\",\"params\":\"True\"}\n";
        assert_eq!(request_method(line).expect("method"), "math.start");
        assert_eq!(request_params_text(line).expect("params"), "True");
        assert_eq!(request_id_text(line).expect("id").as_deref(), Some("1"));
        let reply = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"NOT PROVED\"}\n";
        assert_eq!(response_result_text(reply).expect("result"), "NOT PROVED");
    }

    #[test]
    fn duplicate_keys_fail_closed() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"id\":2,\"result\":\"ok\"}\n";
        assert_eq!(parse_line(line), Err(JsonRpcError::DuplicateKey));
    }

    #[test]
    fn a_control_character_in_output_fails_closed() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\\u0001\"}\n";
        assert_eq!(parse_untrusted_output(line), Err(JsonRpcError::ControlChar));
    }

    #[test]
    fn a_broken_object_fails_closed() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,}\n";
        assert_eq!(parse_line(line), Err(JsonRpcError::BadJson));
    }

    #[test]
    fn eof_without_newline_fails_closed() {
        let line = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\"}";
        assert_eq!(parse_line(line), Err(JsonRpcError::NotObject));
        assert_eq!(parse_untrusted_output(line), Err(JsonRpcError::NotObject));
    }
}
