// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile save, diff, rollback, and copy.
//! The codec sits behind a port. Callers do not parse JSON.
//! A hosted model is kind, name, and key name. The key value stays out.

mod bundle;
mod codec;
pub(crate) mod sha384;
mod store;
mod templates;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path};

use crate::hosted_profile::HostedModelRef;
use crate::model::{LoopDepth, ModelRef};
use crate::safety::Rule;

pub use bundle::{
    check_imported_profile, check_pin, export_profile, import_profile, pin_module, BundleError,
    ImportedProfile, ModulePin, PAYLOAD_CAP,
};
pub use store::{PlainDiff, ProfileStore, Version};
pub use templates::{instantiate, starter_templates, StarterTemplate};

/// Labels for an outside edit at save. The order is fixed.
pub fn save_conflict_labels() -> [&'static str; 3] {
    ["Keep mine", "Keep theirs", "Save as copy"]
}

/// One saved profile. The core stores no domain field.
#[derive(Clone, PartialEq, Eq)]
pub struct Profile {
    id: String,
    owner_id: String,
    name: String,
    tools: Vec<String>,
    model: Option<ModelRef>,
    hosted_model: Option<HostedModelRef>,
    offline_only: bool,
    prompt: String,
    persona: String,
    policy: BTreeMap<String, Rule>,
}

impl Profile {
    pub fn new(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
    ) -> Result<Self, StoreError> {
        Self::new_with_model(id, owner_id, name, tools, None)
    }

    pub fn new_with_model(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
        model: Option<ModelRef>,
    ) -> Result<Self, StoreError> {
        Self::from_parts(id, owner_id, name, tools, model, false)
    }

    pub(crate) fn from_parts(
        id: &str,
        owner_id: &str,
        name: &str,
        tools: Vec<String>,
        model: Option<ModelRef>,
        offline_only: bool,
    ) -> Result<Self, StoreError> {
        if !valid_profile_id(id) {
            return Err(StoreError::BadId);
        }
        let model = match model {
            None => None,
            Some(model) => {
                let mut checked =
                    ModelRef::new(model.kind, &model.name).ok_or(StoreError::BadModel)?;
                if let Some(depth) = model.loop_depth {
                    let depth = LoopDepth::new(depth.get()).ok_or(StoreError::BadModel)?;
                    checked = checked.with_loop_depth(Some(depth));
                }
                Some(checked)
            }
        };
        Ok(Self {
            id: id.to_string(),
            owner_id: owner_id.to_string(),
            name: name.to_string(),
            tools,
            model,
            hosted_model: None,
            offline_only,
            prompt: String::new(),
            persona: String::new(),
            policy: BTreeMap::new(),
        })
    }

    /// Return the same profile with the offline-only flag set.
    /// Turning the flag on drops a hosted model so the profile is not ready for a hosted call.
    pub fn with_offline_only(mut self, offline_only: bool) -> Self {
        self.offline_only = offline_only;
        if offline_only {
            self.hosted_model = None;
        }
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tools(&self) -> &[String] {
        &self.tools
    }

    pub fn model(&self) -> Option<&ModelRef> {
        self.model.as_ref()
    }

    pub fn hosted_model(&self) -> Option<&HostedModelRef> {
        self.hosted_model.as_ref()
    }

    /// True when a hosted model is stored and the profile is not offline only.
    pub fn hosted_ready(&self) -> bool {
        crate::hosted_profile::hosted_ready(self.offline_only, self.hosted_model.as_ref())
    }

    /// Store a hosted model. Clear the local model. Refuse an offline-only profile.
    pub fn with_hosted_model(mut self, hosted: Option<HostedModelRef>) -> Result<Self, StoreError> {
        if hosted.is_some() && self.offline_only {
            return Err(StoreError::BadModel);
        }
        if let Some(model) = hosted.as_ref() {
            let checked = HostedModelRef::new(model.kind, &model.name, model.key_name.as_str())
                .ok_or(StoreError::BadModel)?;
            self.hosted_model = Some(checked);
            self.model = None;
        } else {
            self.hosted_model = None;
        }
        Ok(self)
    }

    pub fn offline_only(&self) -> bool {
        self.offline_only
    }

    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    pub fn persona(&self) -> &str {
        &self.persona
    }

    pub fn policy(&self) -> &BTreeMap<String, Rule> {
        &self.policy
    }

    /// Return the same profile with the prompt text set.
    pub fn with_prompt(mut self, prompt: &str) -> Self {
        self.prompt = prompt.to_string();
        self
    }

    /// Return the same profile with the persona text set.
    pub fn with_persona(mut self, persona: &str) -> Self {
        self.persona = persona.to_string();
        self
    }

    /// Return the same profile with the stored policy map set.
    pub fn with_policy(mut self, policy: BTreeMap<String, Rule>) -> Self {
        self.policy = policy;
        self
    }

    /// Copy prompt, persona, and policy from another profile.
    /// Keep a hosted model when this profile names no local model.
    pub fn with_saved_controls(self, from: &Profile) -> Self {
        let profile = self
            .with_prompt(from.prompt())
            .with_persona(from.persona())
            .with_policy(from.policy().clone());
        if profile.model.is_some() || profile.hosted_model.is_some() || profile.offline_only {
            return profile;
        }
        match from.hosted_model().cloned() {
            Some(model) => profile
                .clone()
                .with_hosted_model(Some(model))
                .unwrap_or(profile),
            None => profile,
        }
    }

    /// A tool that is not on the profile list is Deny.
    /// Else a stored rule wins. Else a declared tool is Ask.
    /// A missing rule never becomes Allow.
    pub fn loop_rule(&self, tool: &str) -> Rule {
        if !self.tools.iter().any(|name| name == tool) {
            return Rule::Deny;
        }
        if let Some(rule) = self.policy.get(tool) {
            return *rule;
        }
        Rule::Ask
    }
}

/// The choice the owner makes after an outside edit stops a save.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveChoice<'a> {
    KeepMine,
    KeepTheirs,
    SaveAsCopy { new_id: &'a str },
}

impl SaveChoice<'_> {
    pub fn label(self) -> &'static str {
        match self {
            Self::KeepMine => "Keep mine",
            Self::KeepTheirs => "Keep theirs",
            Self::SaveAsCopy { .. } => "Save as copy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    OutsideEdit,
    BadId,
    UnknownProfile,
    UnknownVersion,
    Codec,
    Io,
    SameId,
    ProfileExists,
    IdsExhausted,
    BadModel,
    ChoiceNeedsEdit,
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::OutsideEdit => "an outside edit stops this save",
            Self::BadId => "the profile id is not one path segment",
            Self::UnknownProfile => "the profile is not in the store",
            Self::UnknownVersion => "the version is not in the profile",
            Self::Codec => "the profile bytes are not strict JSON",
            Self::Io => "the profile store could not use the files",
            Self::SameId => "the copy uses the same profile id",
            Self::ProfileExists => "the profile id is already in the store",
            Self::IdsExhausted => "the version counter cannot advance",
            Self::BadModel => "the model name is not allowed",
            Self::ChoiceNeedsEdit => "a save choice needs an outside edit",
        };
        formatter.write_str(text)
    }
}

/// One row from a profile list. The name is decoded JSON text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileListRow {
    pub id: String,
    pub name: String,
    pub loop_depth: Option<u8>,
    pub offline_only: bool,
    pub needs_network: Vec<String>,
}

/// The assistant text inside a llama.cpp chat completion. An empty content is absent.
pub fn llama_assistant_text(body: &str) -> Option<String> {
    let value = codec::decode(body.as_bytes()).ok()?;
    let fields = value.object().ok()?;
    let choices = object_value(fields, "choices")?.array().ok()?;
    let first = choices.first()?.object().ok()?;
    let message = object_value(first, "message")?.object().ok()?;
    let text = object_value(message, "content")?.string().ok()?;
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// One integer field on a chat chunk. `Bad` is present and not a positive integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountField {
    Absent,
    Bad,
    Value(u64),
}

/// One server-sent chat chunk. The content is assistant text. It is not the raw line.
#[derive(Clone, PartialEq, Eq)]
pub struct ChatChunk {
    pub content: Option<String>,
    pub predicted_n: CountField,
    pub completion_tokens: CountField,
}

impl fmt::Debug for ChatChunk {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChatChunk")
            .field("content", &self.content.as_ref().map(|_| "<redacted>"))
            .field("predicted_n", &self.predicted_n)
            .field("completion_tokens", &self.completion_tokens)
            .finish()
    }
}

/// Read one `/v1/chat/completions` stream chunk. Malformed JSON yields `None`.
pub fn chat_stream_chunk(body: &str) -> Option<ChatChunk> {
    let value = codec::decode(body.as_bytes()).ok()?;
    let fields = value.object().ok()?;
    let content = chunk_content(fields)?;
    let predicted_n = nested_count(fields, "timings", "predicted_n")?;
    let completion_tokens = nested_count(fields, "usage", "completion_tokens")?;
    Some(ChatChunk {
        content,
        predicted_n,
        completion_tokens,
    })
}

fn chunk_content(fields: &[(String, codec::JsonValue)]) -> Option<Option<String>> {
    let Some(choices) = object_value(fields, "choices") else {
        return Some(None);
    };
    let items = choices.array().ok()?;
    let Some(first) = items.first() else {
        return Some(None);
    };
    let first = first.object().ok()?;
    if let Some(delta) = object_value(first, "delta") {
        return string_field(delta.object().ok()?, "content");
    }
    if let Some(message) = object_value(first, "message") {
        return string_field(message.object().ok()?, "content");
    }
    Some(None)
}

fn string_field(fields: &[(String, codec::JsonValue)], key: &str) -> Option<Option<String>> {
    let Some(value) = object_value(fields, key) else {
        return Some(None);
    };
    match value {
        codec::JsonValue::Null => Some(None),
        codec::JsonValue::String(text) if text.is_empty() => Some(None),
        codec::JsonValue::String(text) => Some(Some(text.clone())),
        _ => None,
    }
}

fn nested_count(
    fields: &[(String, codec::JsonValue)],
    object_key: &str,
    field_key: &str,
) -> Option<CountField> {
    let Some(value) = object_value(fields, object_key) else {
        return Some(CountField::Absent);
    };
    let fields = value.object().ok()?;
    let Some(value) = object_value(fields, field_key) else {
        return Some(CountField::Absent);
    };
    let codec::JsonValue::Number(text) = value else {
        return Some(CountField::Bad);
    };
    Some(match positive_u64(text) {
        Some(number) => CountField::Value(number),
        None => CountField::Bad,
    })
}

fn positive_u64(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    let number = text.parse::<u64>().ok()?;
    if number == 0 {
        None
    } else {
        Some(number)
    }
}

fn object_value<'a>(
    fields: &'a [(String, codec::JsonValue)],
    key: &str,
) -> Option<&'a codec::JsonValue> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// Read profile rows from a JSON array. Invalid JSON yields an empty list.
pub fn profile_list_rows(text: &str) -> Vec<ProfileListRow> {
    let Ok(value) = codec::decode(text.as_bytes()) else {
        return Vec::new();
    };
    let Ok(items) = value.array() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for item in items {
        let Ok(fields) = item.object() else {
            continue;
        };
        let Some(name) = object_string(fields, "name") else {
            continue;
        };
        let id = object_string(fields, "id").unwrap_or_else(|| name.clone());
        rows.push(ProfileListRow {
            id,
            name,
            loop_depth: object_depth(fields),
            offline_only: object_bool(fields, "offline_only").unwrap_or(false),
            needs_network: object_string_list(fields, "needs_network"),
        });
    }
    rows
}

pub(crate) enum JsonScalar {
    String(String),
    Number(String),
    Bool,
}

/// One JSON object of scalars. A nested value rejects the object.
pub(crate) fn json_object_scalars(text: &str) -> Option<Vec<(String, JsonScalar)>> {
    let value = codec::decode(text.as_bytes()).ok()?;
    let fields = value.object().ok()?;
    let mut pairs = Vec::with_capacity(fields.len());
    for (key, item) in fields {
        let scalar = match item {
            codec::JsonValue::String(text) => JsonScalar::String(text.clone()),
            codec::JsonValue::Number(text) => JsonScalar::Number(text.clone()),
            codec::JsonValue::Bool(_) => JsonScalar::Bool,
            _ => return None,
        };
        pairs.push((key.clone(), scalar));
    }
    Some(pairs)
}

fn object_string(fields: &[(String, codec::JsonValue)], key: &str) -> Option<String> {
    fields
        .iter()
        .find(|(name, _)| name == key)?
        .1
        .string()
        .ok()
        .map(str::to_string)
}

fn object_bool(fields: &[(String, codec::JsonValue)], key: &str) -> Option<bool> {
    match &fields.iter().find(|(name, _)| name == key)?.1 {
        codec::JsonValue::Bool(value) => Some(*value),
        _ => None,
    }
}

fn object_string_list(fields: &[(String, codec::JsonValue)], key: &str) -> Vec<String> {
    let Some((_, value)) = fields.iter().find(|(name, _)| name == key) else {
        return Vec::new();
    };
    let Ok(items) = value.array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.string().ok().map(str::to_string))
        .collect()
}

fn object_depth(fields: &[(String, codec::JsonValue)]) -> Option<u8> {
    let item = &fields.iter().find(|(name, _)| name == "loop_depth")?.1;
    match item {
        codec::JsonValue::Null => None,
        codec::JsonValue::Number(_) => {
            let raw = item.canonical_u64().ok()?;
            let narrow = u8::try_from(raw).ok()?;
            LoopDepth::new(narrow).map(|depth| depth.get())
        }
        _ => None,
    }
}

pub(crate) fn valid_profile_id(id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let mut parts = Path::new(id).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(part)), None) => part == id,
        _ => false,
    }
}

/// The read path uses this check. A legacy id can still list, load, and run.
pub fn read_profile_id_ok(id: &str) -> bool {
    valid_profile_id(id)
}

/// Save and bundle ids share this check. The read path still uses `valid_profile_id`.
pub fn saved_profile_id_ok(id: &str) -> bool {
    if !valid_profile_id(id) || id.len() > 64 || id.starts_with('.') {
        return false;
    }
    if id.contains('/') || id.contains('\\') || id.contains(':') {
        return false;
    }
    crate::share::sharing_text_ok(id).is_ok()
}

#[cfg(test)]
mod chat_chunk_tests {
    use super::{chat_stream_chunk, CountField};

    #[test]
    fn a_null_content_delta_is_empty_and_a_number_fails() {
        let role =
            chat_stream_chunk(r#"{"choices":[{"delta":{"role":"assistant","content":null}}]}"#)
                .expect("role");
        assert_eq!(role.content, None);
        assert_eq!(role.predicted_n, CountField::Absent);
        assert!(chat_stream_chunk(r#"{"choices":[{"delta":{"content":1}}]}"#).is_none());
        let text = chat_stream_chunk(r#"{"choices":[{"delta":{"content":"hi"}}]}"#).expect("text");
        assert_eq!(text.content.as_deref(), Some("hi"));
        assert!(!format!("{text:?}").contains("hi"));
        let counts = chat_stream_chunk(
            r#"{"choices":[],"timings":{"predicted_n":4},"usage":{"completion_tokens":9}}"#,
        )
        .expect("counts");
        assert_eq!(counts.content, None);
        assert_eq!(counts.predicted_n, CountField::Value(4));
        assert_eq!(counts.completion_tokens, CountField::Value(9));
    }
}

#[cfg(test)]
mod tests;
