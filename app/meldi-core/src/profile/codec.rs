// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Strict JSON codec for profile files.
//! RFC 8259 allows one syntax. This codec rejects duplicate keys.
//! A hosted model uses kind, name, and key_name. Local kinds stay local.

use std::collections::BTreeMap;

use super::Profile;
use crate::hosted_profile::{parse_hosted_model, HostedKind, HostedModelRef, HOSTED_MODEL_KEYS};
use crate::model::{LocalKind, LoopDepth, ModelRef};
use crate::safety::Rule;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodecError {
    Rejected,
}

pub(crate) trait ProfileCodec {
    fn encode_profile(&self, profile: &Profile) -> Result<Vec<u8>, CodecError>;
    fn decode_profile(&self, bytes: &[u8]) -> Result<Profile, CodecError>;
    fn encode_lock(&self) -> Vec<u8>;
    fn encode_version(&self, timestamp: u64, note: Option<&str>) -> Vec<u8>;
    fn decode_version(&self, bytes: &[u8]) -> Result<(u64, Option<String>), CodecError>;
    fn accept_strict(&self, bytes: &[u8]) -> Result<(), CodecError>;
}

#[derive(Clone, Copy)]
pub(crate) struct StrictJson;

impl ProfileCodec for StrictJson {
    fn encode_profile(&self, profile: &Profile) -> Result<Vec<u8>, CodecError> {
        if profile.hosted_model().is_some() && profile.offline_only() {
            return Err(CodecError::Rejected);
        }
        Ok(encode(&profile_value(profile)))
    }

    fn decode_profile(&self, bytes: &[u8]) -> Result<Profile, CodecError> {
        let value = decode(bytes)?;
        profile_from_value(&value)
    }

    fn encode_lock(&self) -> Vec<u8> {
        encode(&JsonValue::Object(Vec::new()))
    }

    fn encode_version(&self, timestamp: u64, note: Option<&str>) -> Vec<u8> {
        let mut fields = vec![("timestamp".to_string(), JsonValue::number_u64(timestamp))];
        if let Some(note) = note {
            fields.push(("note".to_string(), JsonValue::String(note.to_string())));
        }
        encode(&JsonValue::Object(fields))
    }

    fn decode_version(&self, bytes: &[u8]) -> Result<(u64, Option<String>), CodecError> {
        let value = decode(bytes)?;
        let fields = value.object()?;
        if exact_keys(fields, &["timestamp"]).is_ok() {
            let timestamp = field(fields, "timestamp")?.canonical_u64()?;
            return Ok((timestamp, None));
        }
        exact_keys(fields, &["timestamp", "note"])?;
        let timestamp = field(fields, "timestamp")?.canonical_u64()?;
        let note = field(fields, "note")?.string()?.to_string();
        Ok((timestamp, Some(note)))
    }

    fn accept_strict(&self, bytes: &[u8]) -> Result<(), CodecError> {
        decode(bytes).map(|_| ())
    }
}

fn profile_value(profile: &Profile) -> JsonValue {
    let tools = profile
        .tools()
        .iter()
        .map(|tool| JsonValue::String(tool.clone()))
        .collect();
    let mut modules = vec![("tools".to_string(), JsonValue::Array(tools))];
    if let Some(hosted) = profile.hosted_model() {
        modules.push(("model".to_string(), hosted_model_json(hosted)));
    } else if let Some(model) = profile.model() {
        modules.push(("model".to_string(), model_value(model)));
    }
    JsonValue::Object(vec![
        ("schema_version".to_string(), JsonValue::number_u64(0)),
        (
            "profile_id".to_string(),
            JsonValue::String(profile.id().to_string()),
        ),
        (
            "owner_id".to_string(),
            JsonValue::String(profile.owner_id().to_string()),
        ),
        (
            "name".to_string(),
            JsonValue::String(profile.name().to_string()),
        ),
        ("modules".to_string(), JsonValue::Object(modules)),
        (
            "offline_only".to_string(),
            JsonValue::Bool(profile.offline_only()),
        ),
        (
            "prompt".to_string(),
            JsonValue::String(profile.prompt().to_string()),
        ),
        (
            "persona".to_string(),
            JsonValue::String(profile.persona().to_string()),
        ),
        ("policy".to_string(), policy_value(profile.policy())),
    ])
}

fn policy_value(policy: &BTreeMap<String, Rule>) -> JsonValue {
    let fields = policy
        .iter()
        .map(|(tool, rule)| (tool.clone(), JsonValue::String(rule.as_str().to_string())))
        .collect();
    JsonValue::Object(fields)
}

pub(crate) fn hosted_model_json(model: &HostedModelRef) -> JsonValue {
    let fields = crate::hosted_profile::hosted_model_value(model)
        .into_iter()
        .map(|(key, value)| (key.to_string(), JsonValue::String(value)))
        .collect();
    JsonValue::Object(fields)
}

pub(crate) fn model_value(model: &ModelRef) -> JsonValue {
    let mut fields = vec![(
        "kind".to_string(),
        JsonValue::String(model.kind.as_str().to_string()),
    )];
    if let Some(depth) = model.loop_depth {
        fields.push((
            "loop_depth".to_string(),
            JsonValue::number_u64(u64::from(depth.get())),
        ));
    }
    fields.push(("name".to_string(), JsonValue::String(model.name.clone())));
    JsonValue::Object(fields)
}

fn profile_from_value(value: &JsonValue) -> Result<Profile, CodecError> {
    let fields = value.object()?;
    let extra = read_optional_fields(fields)?;
    if field(fields, "schema_version")?.canonical_u64()? != 0 {
        return Err(CodecError::Rejected);
    }
    let id = field(fields, "profile_id")?.string()?;
    let owner_id = field(fields, "owner_id")?.string()?;
    let name = field(fields, "name")?.string()?;
    let modules = field(fields, "modules")?.object()?;
    let stored = read_model(modules)?;
    let tools_value = field(modules, "tools")?.array()?;
    let mut tools = Vec::with_capacity(tools_value.len());
    for tool in tools_value {
        tools.push(tool.string()?.to_string());
    }
    if !crate::persona::text_ok(&extra.prompt) || !crate::persona::text_ok(&extra.persona) {
        return Err(CodecError::Rejected);
    }
    let policy = strip_undeclared_allow(&tools, extra.policy);
    let (model, hosted) = match stored {
        StoredModel::None => (None, None),
        StoredModel::Local(model) => (Some(model), None),
        StoredModel::Hosted(hosted) => (None, Some(hosted)),
    };
    if hosted.is_some() && extra.offline_only {
        return Err(CodecError::Rejected);
    }
    Profile::from_parts(id, owner_id, name, tools, model, extra.offline_only)
        .map_err(|_| CodecError::Rejected)
        .and_then(|profile| {
            profile
                .with_hosted_model(hosted)
                .map_err(|_| CodecError::Rejected)
        })
        .map(|profile| {
            profile
                .with_prompt(&extra.prompt)
                .with_persona(&extra.persona)
                .with_policy(policy)
        })
}

fn strip_undeclared_allow(
    tools: &[String],
    mut policy: BTreeMap<String, Rule>,
) -> BTreeMap<String, Rule> {
    policy.retain(|tool, rule| *rule != Rule::Allow || tools.iter().any(|name| name == tool));
    policy
}

struct OptionalFields {
    offline_only: bool,
    prompt: String,
    persona: String,
    policy: BTreeMap<String, Rule>,
}

/// Missing optional fields use the safe defaults.
/// `offline_only` is false. `prompt` and `persona` are empty. `policy` has no stored rules.
fn read_optional_fields(fields: &[(String, JsonValue)]) -> Result<OptionalFields, CodecError> {
    let required = [
        "schema_version",
        "profile_id",
        "owner_id",
        "name",
        "modules",
    ];
    let optional = ["offline_only", "prompt", "persona", "policy"];
    keys_are_allowed(fields, &required, &optional)?;
    let offline_only = match optional_field(fields, "offline_only") {
        Some(value) => value.boolean()?,
        None => false,
    };
    let prompt = match optional_field(fields, "prompt") {
        Some(value) => value.string()?.to_string(),
        None => String::new(),
    };
    let persona = match optional_field(fields, "persona") {
        Some(value) => value.string()?.to_string(),
        None => String::new(),
    };
    let policy = match optional_field(fields, "policy") {
        Some(value) => read_policy(value)?,
        None => BTreeMap::new(),
    };
    Ok(OptionalFields {
        offline_only,
        prompt,
        persona,
        policy,
    })
}

fn read_policy(value: &JsonValue) -> Result<BTreeMap<String, Rule>, CodecError> {
    let fields = value.object()?;
    let mut policy = BTreeMap::new();
    for (tool, rule_value) in fields {
        if tool.is_empty() {
            return Err(CodecError::Rejected);
        }
        let rule = Rule::parse(rule_value.string()?).ok_or(CodecError::Rejected)?;
        if policy.insert(tool.clone(), rule).is_some() {
            return Err(CodecError::Rejected);
        }
    }
    Ok(policy)
}

fn optional_field<'a>(fields: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

pub(crate) fn keys_are_allowed(
    fields: &[(String, JsonValue)],
    required: &[&str],
    optional: &[&str],
) -> Result<(), CodecError> {
    for key in required {
        if fields.iter().all(|(name, _)| name != key) {
            return Err(CodecError::Rejected);
        }
    }
    for (name, _) in fields {
        let known =
            required.iter().any(|key| key == name) || optional.iter().any(|key| key == name);
        if !known {
            return Err(CodecError::Rejected);
        }
    }
    Ok(())
}

enum StoredModel {
    None,
    Local(ModelRef),
    Hosted(HostedModelRef),
}

fn read_model(modules: &[(String, JsonValue)]) -> Result<StoredModel, CodecError> {
    let has_model = modules.iter().any(|(key, _)| key == "model");
    if has_model {
        exact_keys(modules, &["model", "tools"])?;
    } else {
        exact_keys(modules, &["tools"])?;
        return Ok(StoredModel::None);
    }
    let fields = field(modules, "model")?.object()?;
    let kind = field(fields, "kind")?.string()?;
    if HostedKind::parse(kind).is_some() {
        return hosted_from_fields(fields).map(StoredModel::Hosted);
    }
    model_from_fields(fields)
        .map(StoredModel::Local)
        .map_err(|_| CodecError::Rejected)
}

fn hosted_from_fields(fields: &[(String, JsonValue)]) -> Result<HostedModelRef, CodecError> {
    exact_keys(fields, &HOSTED_MODEL_KEYS)?;
    let kind = field(fields, "kind")?.string()?;
    let name = field(fields, "name")?.string()?;
    let key_name = field(fields, "key_name")?.string()?;
    parse_hosted_model(kind, name, key_name).ok_or(CodecError::Rejected)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelFieldError {
    Codec,
    BadName,
}

pub(crate) fn model_from_fields(
    fields: &[(String, JsonValue)],
) -> Result<ModelRef, ModelFieldError> {
    let loop_depth = read_loop_depth(fields).map_err(|_| ModelFieldError::Codec)?;
    let kind = LocalKind::parse(
        field(fields, "kind")
            .map_err(|_| ModelFieldError::Codec)?
            .string()
            .map_err(|_| ModelFieldError::Codec)?,
    )
    .ok_or(ModelFieldError::Codec)?;
    let name = field(fields, "name")
        .map_err(|_| ModelFieldError::Codec)?
        .string()
        .map_err(|_| ModelFieldError::Codec)?;
    let model = ModelRef::new(kind, name).ok_or(ModelFieldError::BadName)?;
    Ok(model.with_loop_depth(loop_depth))
}

fn read_loop_depth(fields: &[(String, JsonValue)]) -> Result<Option<LoopDepth>, CodecError> {
    let has_depth = fields.iter().any(|(key, _)| key == "loop_depth");
    if has_depth {
        exact_keys(fields, &["kind", "loop_depth", "name"])?;
        let raw = field(fields, "loop_depth")?.canonical_u64()?;
        let narrow = u8::try_from(raw).map_err(|_| CodecError::Rejected)?;
        LoopDepth::new(narrow).map(Some).ok_or(CodecError::Rejected)
    } else {
        exact_keys(fields, &["kind", "name"])?;
        Ok(None)
    }
}

fn field<'a>(fields: &'a [(String, JsonValue)], key: &str) -> Result<&'a JsonValue, CodecError> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .ok_or(CodecError::Rejected)
}

pub(crate) fn exact_keys(fields: &[(String, JsonValue)], keys: &[&str]) -> Result<(), CodecError> {
    if fields.len() != keys.len() {
        return Err(CodecError::Rejected);
    }
    for key in keys {
        if fields.iter().all(|(name, _)| name != key) {
            return Err(CodecError::Rejected);
        }
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub(crate) fn number_u64(value: u64) -> Self {
        Self::Number(value.to_string())
    }

    pub(crate) fn object(&self) -> Result<&[(String, JsonValue)], CodecError> {
        match self {
            Self::Object(fields) => Ok(fields),
            _ => Err(CodecError::Rejected),
        }
    }

    pub(crate) fn array(&self) -> Result<&[JsonValue], CodecError> {
        match self {
            Self::Array(items) => Ok(items),
            _ => Err(CodecError::Rejected),
        }
    }

    pub(crate) fn string(&self) -> Result<&str, CodecError> {
        match self {
            Self::String(text) => Ok(text),
            _ => Err(CodecError::Rejected),
        }
    }

    pub(crate) fn boolean(&self) -> Result<bool, CodecError> {
        match self {
            Self::Bool(value) => Ok(*value),
            _ => Err(CodecError::Rejected),
        }
    }

    pub(crate) fn canonical_u64(&self) -> Result<u64, CodecError> {
        let Self::Number(text) = self else {
            return Err(CodecError::Rejected);
        };
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(CodecError::Rejected);
        }
        if text.len() > 1 && text.starts_with('0') {
            return Err(CodecError::Rejected);
        }
        text.parse().map_err(|_| CodecError::Rejected)
    }
}

pub(crate) fn encode(value: &JsonValue) -> Vec<u8> {
    let mut out = Vec::new();
    write_value(&mut out, value);
    out
}

fn write_value(out: &mut Vec<u8>, value: &JsonValue) {
    match value {
        JsonValue::Null => out.extend_from_slice(b"null"),
        JsonValue::Bool(true) => out.extend_from_slice(b"true"),
        JsonValue::Bool(false) => out.extend_from_slice(b"false"),
        JsonValue::Number(text) => out.extend_from_slice(text.as_bytes()),
        JsonValue::String(text) => write_string(out, text),
        JsonValue::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_value(out, item);
            }
            out.push(b']');
        }
        JsonValue::Object(fields) => {
            out.push(b'{');
            for (index, (key, item)) in fields.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_string(out, key);
                out.push(b':');
                write_value(out, item);
            }
            out.push(b'}');
        }
    }
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    out.push(b'"');
    for ch in text.chars() {
        match ch {
            '"' => out.extend_from_slice(br#"\""#),
            '\\' => out.extend_from_slice(br#"\\"#),
            '\u{0008}' => out.extend_from_slice(br#"\b"#),
            '\u{000c}' => out.extend_from_slice(br#"\f"#),
            '\n' => out.extend_from_slice(br#"\n"#),
            '\r' => out.extend_from_slice(br#"\r"#),
            '\t' => out.extend_from_slice(br#"\t"#),
            control if (control as u32) < 0x20 => {
                let escaped = format!("\\u{code:04x}", code = control as u32);
                out.extend_from_slice(escaped.as_bytes());
            }
            other => {
                let mut buf = [0; 4];
                out.extend_from_slice(other.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    out.push(b'"');
}

const MAX_JSON_DEPTH: usize = 32;

pub(crate) fn decode(bytes: &[u8]) -> Result<JsonValue, CodecError> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(CodecError::Rejected);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CodecError::Rejected)?;
    let mut parser = Parser {
        text,
        index: 0,
        depth: 0,
    };
    parser.skip_ws()?;
    if parser.done() {
        return Err(CodecError::Rejected);
    }
    let value = parser.parse_value()?;
    parser.skip_ws()?;
    if parser.done() {
        Ok(value)
    } else {
        Err(CodecError::Rejected)
    }
}

struct Parser<'a> {
    text: &'a str,
    index: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn done(&self) -> bool {
        self.index >= self.text.len()
    }

    fn rest(&self) -> &'a str {
        &self.text[self.index..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Result<char, CodecError> {
        let ch = self.peek().ok_or(CodecError::Rejected)?;
        self.index += ch.len_utf8();
        Ok(ch)
    }

    fn skip_ws(&mut self) -> Result<(), CodecError> {
        while let Some(ch) = self.peek() {
            if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                self.bump()?;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn parse_value(&mut self) -> Result<JsonValue, CodecError> {
        let ch = self.peek().ok_or(CodecError::Rejected)?;
        match ch {
            'n' => self.literal("null", JsonValue::Null),
            't' => self.literal("true", JsonValue::Bool(true)),
            'f' => self.literal("false", JsonValue::Bool(false)),
            '"' => Ok(JsonValue::String(self.parse_string()?)),
            '[' => self.parse_array(),
            '{' => self.parse_object(),
            '-' | '0'..='9' => self.parse_number(),
            _ => Err(CodecError::Rejected),
        }
    }

    fn literal(&mut self, word: &str, value: JsonValue) -> Result<JsonValue, CodecError> {
        if !self.rest().starts_with(word) {
            return Err(CodecError::Rejected);
        }
        let end = self.index + word.len();
        if self
            .text
            .as_bytes()
            .get(end)
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(CodecError::Rejected);
        }
        self.index = end;
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<JsonValue, CodecError> {
        self.enter()?;
        let result = self.parse_array_body();
        self.depth -= 1;
        result
    }

    fn parse_array_body(&mut self) -> Result<JsonValue, CodecError> {
        self.bump()?;
        self.skip_ws()?;
        let mut items = Vec::new();
        if self.peek() == Some(']') {
            self.bump()?;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws()?;
            match self.peek() {
                Some(',') => {
                    self.bump()?;
                    self.skip_ws()?;
                    if self.peek() == Some(']') {
                        return Err(CodecError::Rejected);
                    }
                }
                Some(']') => {
                    self.bump()?;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(CodecError::Rejected),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, CodecError> {
        self.enter()?;
        let result = self.parse_object_body();
        self.depth -= 1;
        result
    }

    fn enter(&mut self) -> Result<(), CodecError> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(CodecError::Rejected);
        }
        self.depth += 1;
        Ok(())
    }

    fn parse_object_body(&mut self) -> Result<JsonValue, CodecError> {
        self.bump()?;
        self.skip_ws()?;
        let mut fields = Vec::new();
        if self.peek() == Some('}') {
            self.bump()?;
            return Ok(JsonValue::Object(fields));
        }
        loop {
            if self.peek() != Some('"') {
                return Err(CodecError::Rejected);
            }
            let key = self.parse_string()?;
            if fields.iter().any(|(existing, _)| existing == &key) {
                return Err(CodecError::Rejected);
            }
            self.skip_ws()?;
            if self.bump()? != ':' {
                return Err(CodecError::Rejected);
            }
            self.skip_ws()?;
            fields.push((key, self.parse_value()?));
            self.skip_ws()?;
            match self.peek() {
                Some(',') => {
                    self.bump()?;
                    self.skip_ws()?;
                    if self.peek() == Some('}') {
                        return Err(CodecError::Rejected);
                    }
                }
                Some('}') => {
                    self.bump()?;
                    return Ok(JsonValue::Object(fields));
                }
                _ => return Err(CodecError::Rejected),
            }
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue, CodecError> {
        let start = self.index;
        if self.peek() == Some('-') {
            self.bump()?;
        }
        match self.peek() {
            Some('0') => {
                self.bump()?;
                if matches!(self.peek(), Some('0'..='9')) {
                    return Err(CodecError::Rejected);
                }
            }
            Some('1'..='9') => {
                self.bump()?;
                while matches!(self.peek(), Some('0'..='9')) {
                    self.bump()?;
                }
            }
            _ => return Err(CodecError::Rejected),
        }
        if self.peek() == Some('.') {
            self.bump()?;
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(CodecError::Rejected);
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.bump()?;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.bump()?;
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump()?;
            }
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(CodecError::Rejected);
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.bump()?;
            }
        }
        Ok(JsonValue::Number(self.text[start..self.index].to_string()))
    }

    fn parse_string(&mut self) -> Result<String, CodecError> {
        if self.bump()? != '"' {
            return Err(CodecError::Rejected);
        }
        let mut out = String::new();
        loop {
            let ch = self.bump()?;
            match ch {
                '"' => return Ok(out),
                '\\' => out.push(self.parse_escape()?),
                control if (control as u32) < 0x20 => return Err(CodecError::Rejected),
                other => out.push(other),
            }
        }
    }

    fn parse_escape(&mut self) -> Result<char, CodecError> {
        let ch = self.bump()?;
        match ch {
            '"' | '\\' | '/' => Ok(ch),
            'b' => Ok('\u{0008}'),
            'f' => Ok('\u{000c}'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            't' => Ok('\t'),
            'u' => self.parse_unicode(),
            _ => Err(CodecError::Rejected),
        }
    }

    fn parse_unicode(&mut self) -> Result<char, CodecError> {
        let unit = self.hex4()?;
        if (0xDC00..=0xDFFF).contains(&unit) {
            return Err(CodecError::Rejected);
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            if !self.rest().starts_with("\\u") {
                return Err(CodecError::Rejected);
            }
            self.index += 2;
            let low = self.hex4()?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(CodecError::Rejected);
            }
            let code = 0x10000 + (((u32::from(unit) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
            char::from_u32(code).ok_or(CodecError::Rejected)
        } else {
            char::from_u32(u32::from(unit)).ok_or(CodecError::Rejected)
        }
    }

    fn hex4(&mut self) -> Result<u16, CodecError> {
        let bytes = self.rest().as_bytes();
        if bytes.len() < 4 || !bytes[..4].iter().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(CodecError::Rejected);
        }
        let digits = std::str::from_utf8(&bytes[..4]).map_err(|_| CodecError::Rejected)?;
        self.index += 4;
        u16::from_str_radix(digits, 16).map_err(|_| CodecError::Rejected)
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn a_deep_array_fails_closed() {
        let deep = vec![b'['; 65_536];
        assert!(decode(&deep).is_err());
        let mut ok = vec![b'['; 32];
        ok.extend(std::iter::repeat_n(b']', 32));
        assert!(decode(&ok).is_ok());
        let mut over = vec![b'['; 33];
        over.extend(std::iter::repeat_n(b']', 33));
        assert!(decode(&over).is_err());
    }

    #[test]
    fn a_short_unicode_escape_does_not_panic() {
        let text = "\"\\u000é\"";
        assert!(decode(text.as_bytes()).is_err());
    }
}
