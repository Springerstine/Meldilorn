// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Read one answer field from a local model response.
//! This module does not open a socket.

use meldi_core::{ClientError, LocalKind};

/// Read the answer text. Ollama uses `response`. llama.cpp uses the first choice content.
pub fn read_answer_text(kind: LocalKind, body: &str) -> Result<String, ClientError> {
    let value = parse_json(body).map_err(|_| ClientError::BadAnswer)?;
    let text = match kind {
        LocalKind::Ollama => object_string(&value, "response")?,
        LocalKind::LlamaCpp => llama_content(&value)?,
    };
    if text.is_empty() {
        return Err(ClientError::BadAnswer);
    }
    Ok(text)
}

fn llama_content(value: &Json) -> Result<String, ClientError> {
    let choices = match value {
        Json::Object(fields) => fields
            .iter()
            .find(|(key, _)| key == "choices")
            .map(|(_, item)| item)
            .ok_or(ClientError::BadAnswer)?,
        _ => return Err(ClientError::BadAnswer),
    };
    let Json::Array(items) = choices else {
        return Err(ClientError::BadAnswer);
    };
    let Some(first) = items.first() else {
        return Err(ClientError::BadAnswer);
    };
    let Json::Object(message_fields) = first else {
        return Err(ClientError::BadAnswer);
    };
    let message = message_fields
        .iter()
        .find(|(key, _)| key == "message")
        .map(|(_, item)| item)
        .ok_or(ClientError::BadAnswer)?;
    object_string(message, "content")
}

fn object_string(value: &Json, key: &str) -> Result<String, ClientError> {
    let Json::Object(fields) = value else {
        return Err(ClientError::BadAnswer);
    };
    match fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, item)| item)
    {
        Some(Json::String(text)) => Ok(text.clone()),
        _ => Err(ClientError::BadAnswer),
    }
}

enum Json {
    Null,
    Bool,
    Number,
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

const MAX_JSON_DEPTH: usize = 32;

fn parse_json(text: &str) -> Result<Json, ()> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        index: 0,
        depth: 0,
    };
    let value = parser.value()?;
    parser.skip();
    if parser.index != parser.bytes.len() {
        return Err(());
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    index: usize,
    depth: usize,
}

impl Parser<'_> {
    fn value(&mut self) -> Result<Json, ()> {
        self.skip();
        let byte = self.peek().ok_or(())?;
        match byte {
            b'n' => self.literal(b"null").map(|_| Json::Null),
            b't' => self.literal(b"true").map(|_| Json::Bool),
            b'f' => self.literal(b"false").map(|_| Json::Bool),
            b'"' => Ok(Json::String(self.string()?)),
            b'[' => self.array(),
            b'{' => self.object(),
            b'-' | b'0'..=b'9' => {
                self.number()?;
                Ok(Json::Number)
            }
            _ => Err(()),
        }
    }

    fn array(&mut self) -> Result<Json, ()> {
        self.enter()?;
        let result = self.array_body();
        self.depth -= 1;
        result
    }

    fn array_body(&mut self) -> Result<Json, ()> {
        self.bump(b'[')?;
        let mut items = Vec::new();
        self.skip();
        if self.peek() == Some(b']') {
            self.index += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip();
            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                }
                Some(b']') => {
                    self.index += 1;
                    break;
                }
                _ => return Err(()),
            }
        }
        Ok(Json::Array(items))
    }

    fn object(&mut self) -> Result<Json, ()> {
        self.enter()?;
        let result = self.object_body();
        self.depth -= 1;
        result
    }

    fn object_body(&mut self) -> Result<Json, ()> {
        self.bump(b'{')?;
        let mut fields = Vec::new();
        self.skip();
        if self.peek() == Some(b'}') {
            self.index += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip();
            if self.peek() != Some(b'"') {
                return Err(());
            }
            let key = self.string()?;
            self.skip();
            self.bump(b':')?;
            let value = self.value()?;
            if fields.iter().any(|(name, _)| name == &key) {
                return Err(());
            }
            fields.push((key, value));
            self.skip();
            match self.peek() {
                Some(b',') => self.index += 1,
                Some(b'}') => {
                    self.index += 1;
                    break;
                }
                _ => return Err(()),
            }
        }
        Ok(Json::Object(fields))
    }

    fn string(&mut self) -> Result<String, ()> {
        self.bump(b'"')?;
        let mut out = String::new();
        while let Some(byte) = self.peek() {
            self.index += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let escaped = self.peek().ok_or(())?;
                    self.index += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.unicode_char()?),
                        _ => return Err(()),
                    }
                }
                byte if byte < 0x20 => return Err(()),
                _ => {
                    let width = utf8_width(byte)?;
                    let start = self.index - 1;
                    let end = start + width;
                    if end > self.bytes.len() {
                        return Err(());
                    }
                    let text = std::str::from_utf8(&self.bytes[start..end]).map_err(|_| ())?;
                    out.push_str(text);
                    self.index = end;
                }
            }
        }
        Err(())
    }

    fn enter(&mut self) -> Result<(), ()> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(());
        }
        self.depth += 1;
        Ok(())
    }

    fn unicode_char(&mut self) -> Result<char, ()> {
        let unit = self.hex4()?;
        if (0xDC00..=0xDFFF).contains(&unit) {
            return Err(());
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            if self.peek() != Some(b'\\') {
                return Err(());
            }
            self.index += 1;
            if self.peek() != Some(b'u') {
                return Err(());
            }
            self.index += 1;
            let low = self.hex4()?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(());
            }
            let code = 0x10000 + (((u32::from(unit) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
            char::from_u32(code).ok_or(())
        } else {
            char::from_u32(u32::from(unit)).ok_or(())
        }
    }

    fn hex4(&mut self) -> Result<u16, ()> {
        if self.index + 4 > self.bytes.len() {
            return Err(());
        }
        let digits = &self.bytes[self.index..self.index + 4];
        if !digits.iter().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(());
        }
        let text = std::str::from_utf8(digits).map_err(|_| ())?;
        self.index += 4;
        u16::from_str_radix(text, 16).map_err(|_| ())
    }

    fn number(&mut self) -> Result<(), ()> {
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.index += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(());
                }
            }
            Some(b'1'..=b'9') => {
                self.index += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.index += 1;
                }
            }
            _ => return Err(()),
        }
        if self.peek() == Some(b'.') {
            self.index += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(());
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
                return Err(());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        Ok(())
    }

    fn literal(&mut self, text: &[u8]) -> Result<(), ()> {
        if self.bytes[self.index..].starts_with(text) {
            self.index += text.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn bump(&mut self, byte: u8) -> Result<(), ()> {
        self.skip();
        if self.peek() == Some(byte) {
            self.index += 1;
            Ok(())
        } else {
            Err(())
        }
    }

    fn skip(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.index += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }
}

fn utf8_width(byte: u8) -> Result<usize, ()> {
    if byte < 0x80 {
        Ok(1)
    } else if byte & 0b1110_0000 == 0b1100_0000 {
        Ok(2)
    } else if byte & 0b1111_0000 == 0b1110_0000 {
        Ok(3)
    } else if byte & 0b1111_1000 == 0b1111_0000 {
        Ok(4)
    } else {
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_json, read_answer_text};
    use meldi_core::{ClientError, LocalKind};

    #[test]
    fn ollama_and_llama_answers_are_read() {
        let ollama =
            read_answer_text(LocalKind::Ollama, r#"{"response":"ready"}"#).expect("ollama");
        assert_eq!(ollama, "ready");
        let llama = read_answer_text(
            LocalKind::LlamaCpp,
            r#"{"choices":[{"message":{"content":"ready"}}]}"#,
        )
        .expect("llama");
        assert_eq!(llama, "ready");
    }

    #[test]
    fn floats_exponents_and_surrogate_pairs_parse() {
        let fraction = read_answer_text(LocalKind::Ollama, r#"{"response":"ready","n":1.5}"#)
            .expect("fraction");
        assert_eq!(fraction, "ready");
        let exponent = read_answer_text(LocalKind::Ollama, r#"{"response":"ready","n":1.5e1}"#)
            .expect("exponent");
        assert_eq!(exponent, "ready");
        let signed = read_answer_text(
            LocalKind::LlamaCpp,
            r#"{"choices":[{"message":{"content":"ready"},"n":1E-2}]}"#,
        )
        .expect("signed");
        assert_eq!(signed, "ready");
        let smile =
            read_answer_text(LocalKind::Ollama, r#"{"response":"\uD83D\uDE00"}"#).expect("pair");
        assert_eq!(smile, "\u{1F600}");
        assert_eq!(
            read_answer_text(LocalKind::Ollama, r#"{"response":"\uDE00"}"#),
            Err(ClientError::BadAnswer)
        );
    }

    #[test]
    fn a_deep_document_is_rejected() {
        let mut ok = vec![b'['; 32];
        ok.extend(std::iter::repeat_n(b']', 32));
        assert!(parse_json(std::str::from_utf8(&ok).expect("utf8")).is_ok());
        let mut over = vec![b'['; 33];
        over.extend(std::iter::repeat_n(b']', 33));
        assert!(parse_json(std::str::from_utf8(&over).expect("utf8")).is_err());
    }

    #[test]
    fn a_bad_or_empty_answer_fails() {
        assert_eq!(
            read_answer_text(LocalKind::Ollama, "{"),
            Err(ClientError::BadAnswer)
        );
        assert_eq!(
            read_answer_text(LocalKind::Ollama, r#"{"response":""}"#),
            Err(ClientError::BadAnswer)
        );
        assert_eq!(
            read_answer_text(LocalKind::LlamaCpp, r#"{"choices":[]}"#),
            Err(ClientError::BadAnswer)
        );
        assert_eq!(
            read_answer_text(LocalKind::Ollama, r#"{"text":"ready"}"#),
            Err(ClientError::BadAnswer)
        );
    }
}
