// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Server-sent chat completions.
//! This module does not open a socket.

use meldi_core::{chat_stream_chunk, ClientError, CountField};

/// One parsed stream. The text is assistant text. It is not a prompt.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedStream {
    pub text: String,
    pub completion_tokens: u64,
}

impl std::fmt::Debug for ParsedStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ParsedStream")
            .field("text", &"<redacted>")
            .field("completion_tokens", &self.completion_tokens)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SseStep {
    Continue,
    FirstContent,
    Done,
}

/// Incremental llama-server event parser.
pub struct SseParser {
    text: String,
    predicted_n: Option<u64>,
    completion_tokens: Option<u64>,
    saw_done: bool,
    saw_content: bool,
    bytes: u64,
    cap: u64,
}

impl SseParser {
    pub fn new(cap: u64) -> Self {
        Self {
            text: String::new(),
            predicted_n: None,
            completion_tokens: None,
            saw_done: false,
            saw_content: false,
            bytes: 0,
            cap,
        }
    }

    pub fn push_line(&mut self, line: &str) -> Result<SseStep, ClientError> {
        let extra = u64::try_from(line.len())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        self.bytes = self.bytes.saturating_add(extra);
        if self.bytes > self.cap || extra > self.cap {
            return Err(ClientError::BodyTooLarge);
        }
        if self.saw_done {
            return Err(ClientError::BadAnswer);
        }
        let Some(data) = event_data(line) else {
            return Ok(SseStep::Continue);
        };
        if data == "[DONE]" {
            self.saw_done = true;
            return Ok(SseStep::Done);
        }
        let Some(chunk) = chat_stream_chunk(data) else {
            return Err(ClientError::BadAnswer);
        };
        if matches!(chunk.predicted_n, CountField::Bad)
            || matches!(chunk.completion_tokens, CountField::Bad)
        {
            return Err(ClientError::BadAnswer);
        }
        if let CountField::Value(number) = chunk.predicted_n {
            self.predicted_n = Some(number);
        }
        if let CountField::Value(number) = chunk.completion_tokens {
            self.completion_tokens = Some(number);
        }
        if let Some(content) = chunk.content {
            self.text.push_str(&content);
            if !self.saw_content {
                self.saw_content = true;
                return Ok(SseStep::FirstContent);
            }
        }
        Ok(SseStep::Continue)
    }

    pub fn finish(&self) -> Result<ParsedStream, ClientError> {
        if !self.saw_done || !self.saw_content {
            return Err(ClientError::BadAnswer);
        }
        let completion_tokens = self
            .predicted_n
            .or(self.completion_tokens)
            .ok_or(ClientError::BadAnswer)?;
        Ok(ParsedStream {
            text: self.text.clone(),
            completion_tokens,
        })
    }
}

/// Parse one complete SSE body. A missing end marker is rejected.
#[cfg(test)]
pub fn parse_sse_block(body: &str, cap: u64) -> Result<ParsedStream, ClientError> {
    if u64::try_from(body.len()).unwrap_or(u64::MAX) > cap {
        return Err(ClientError::BodyTooLarge);
    }
    let mut parser = SseParser::new(cap);
    let mut saw_done = false;
    for line in body.split('\n') {
        if parser.push_line(line.trim_end_matches('\r'))? == SseStep::Done {
            saw_done = true;
            break;
        }
    }
    if !saw_done {
        return Err(ClientError::BadAnswer);
    }
    parser.finish()
}

fn event_data(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(':') {
        return None;
    }
    let rest = line.strip_prefix("data:")?;
    Some(rest.trim_start())
}

#[cfg(test)]
mod tests {
    use super::{parse_sse_block, SseParser, SseStep};
    use meldi_core::{passing_answer, tool_suite, ClientError};

    fn escaped_content(content: &str) -> String {
        let mut escaped = String::new();
        for ch in content.chars() {
            match ch {
                '"' => escaped.push_str("\\\""),
                '\\' => escaped.push_str("\\\\"),
                other => escaped.push(other),
            }
        }
        escaped
    }

    #[test]
    fn a_stream_unwraps_escaped_tool_json_and_real_tokens() {
        let case = &tool_suite()[0];
        let inner = passing_answer(case);
        let body = format!(
            "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{}\"}}}}]}}\n\ndata: {{\"choices\":[{{\"delta\":{{}}}}],\"timings\":{{\"predicted_n\":4}},\"usage\":{{\"completion_tokens\":9}}}}\n\ndata: [DONE]\n",
            escaped_content(&inner)
        );
        let parsed = parse_sse_block(&body, 16 * 1024 * 1024).expect("stream");
        assert_eq!(parsed.text, inner);
        assert_eq!(parsed.completion_tokens, 4);
        assert!(!format!("{parsed:?}").contains("prompt"));
    }

    #[test]
    fn usage_tokens_are_used_when_predicted_n_is_absent() {
        let body = "data: {\"choices\":[{\"delta\":{\"content\":\"ab\"}}]}\n\ndata: {\"usage\":{\"completion_tokens\":7}}\n\ndata: [DONE]\n";
        let parsed = parse_sse_block(body, 1024).expect("stream");
        assert_eq!(parsed.text, "ab");
        assert_eq!(parsed.completion_tokens, 7);
    }

    #[test]
    fn a_bad_stream_fails_closed() {
        let cap = 1024_u64;
        assert_eq!(
            parse_sse_block(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ab\"}}]}\n",
                cap
            ),
            Err(ClientError::BadAnswer)
        );
        assert_eq!(
            parse_sse_block(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ab\"}}]}\n\ndata: {\"timings\":{\"predicted_n\":0}}\n\ndata: [DONE]\n",
                cap
            ),
            Err(ClientError::BadAnswer)
        );
        assert_eq!(
            parse_sse_block(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ab\"}}]}\n\ndata: {not json}\n\ndata: [DONE]\n",
                cap
            ),
            Err(ClientError::BadAnswer)
        );
        let mut parser = SseParser::new(8);
        let err = parser.push_line("data: {\"choices\":[{\"delta\":{\"content\":\"too-long\"}}]}");
        assert_eq!(err, Err(ClientError::BodyTooLarge));
    }

    #[test]
    fn the_first_non_empty_delta_is_marked() {
        let mut parser = SseParser::new(1024);
        assert_eq!(
            parser
                .push_line("data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}")
                .expect("role"),
            SseStep::Continue
        );
        assert_eq!(
            parser
                .push_line("data: {\"choices\":[{\"delta\":{\"content\":\"\"}}]}")
                .expect("empty"),
            SseStep::Continue
        );
        assert_eq!(
            parser
                .push_line("data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}")
                .expect("text"),
            SseStep::FirstContent
        );
    }
}
