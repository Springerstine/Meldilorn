// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local model picker. Hosted rows stay out until ADR-0023 is ACCEPTED.
//! This module does not open a socket. It does not store a secret.
//! The later merge re-exports these items from `lib.rs`.

#![allow(dead_code)]

use crate::model::{LocalKind, LoopDepth, ModelRef};
use crate::offline::{allow_model_call, url_is_loopback};
use crate::profile::Profile;
use crate::ui::ModelPickerView;

/// The two local kinds the picker may show.
pub const LOCAL_KINDS: [&str; 2] = ["ollama", "llama_cpp"];

/// Default Ollama URL. The store keeps this host and port.
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";

/// Default llama.cpp URL. The store keeps this host and port.
pub const DEFAULT_LLAMA_URL: &str = "http://127.0.0.1:8080";

/// Build the picker view from a saved profile and the owner endpoint URL.
pub fn view_for(profile: &Profile, endpoint_url: &str) -> ModelPickerView {
    match profile.model() {
        Some(model) => ModelPickerView {
            kind: model.kind.as_str().to_string(),
            name: model.name.clone(),
            loop_depth: model.loop_depth.map(LoopDepth::get),
            endpoint_url: endpoint_url.to_string(),
        },
        None => ModelPickerView {
            kind: String::new(),
            name: String::new(),
            loop_depth: None,
            endpoint_url: endpoint_url.to_string(),
        },
    }
}

/// Parse picker fields into a local `ModelRef`. A hosted kind is refused.
pub fn parse_local_model(
    kind: &str,
    name: &str,
    loop_depth: &str,
) -> Result<ModelRef, &'static str> {
    let kind = LocalKind::parse(kind).ok_or("the model kind is not known")?;
    let depth = LoopDepth::parse_field(loop_depth)?;
    ModelRef::new(kind, name)
        .map(|model| model.with_loop_depth(depth))
        .ok_or("the model name is not allowed")
}

/// Keep the store rule, the PR 50 loopback parser, and the offline-only model rule.
pub fn endpoint_allowed(url: &str, offline_only: bool) -> Result<(), &'static str> {
    if !store_url_ok(url) {
        return Err("the local model endpoint is not allowed");
    }
    let loopback = url_is_loopback(url);
    if !loopback {
        return Err("the local model endpoint is not allowed");
    }
    allow_model_call(offline_only, loopback).map_err(|_| "this profile stays on this computer")
}

/// The store accepts only `http://127.0.0.1` and ports 11434 and 8080.
fn store_url_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://127.0.0.1:") else {
        return false;
    };
    if rest.contains('@') || rest.contains('?') || rest.contains('#') || rest.contains('\\') {
        return false;
    }
    let (port_text, path) = match rest.split_once('/') {
        Some((port, path)) => (port, path),
        None => (rest, ""),
    };
    if !path.is_empty() {
        return false;
    }
    matches!(port_text, "11434" | "8080")
}

/// Write `ModelRef` on a copy of the saved profile. Keep the other saved fields.
pub fn profile_with_model(saved: &Profile, model: ModelRef) -> Result<Profile, &'static str> {
    Profile::new_with_model(
        saved.id(),
        saved.owner_id(),
        saved.name(),
        saved.tools().to_vec(),
        Some(model),
    )
    .map(|profile| {
        profile
            .with_offline_only(saved.offline_only())
            .with_saved_controls(saved)
    })
    .map_err(|_| "the profile was not accepted")
}

#[cfg(test)]
mod tests {
    use super::{
        endpoint_allowed, parse_local_model, profile_with_model, view_for, DEFAULT_LLAMA_URL,
        DEFAULT_OLLAMA_URL, LOCAL_KINDS,
    };
    use crate::model::{LocalKind, LoopDepth, ModelRef};
    use crate::offline::url_is_loopback;
    use crate::profile::Profile;
    use crate::safety::Rule;
    use std::collections::BTreeMap;

    fn saved_profile() -> Profile {
        let model = ModelRef::new(LocalKind::Ollama, "llama3")
            .expect("name")
            .with_loop_depth(Some(LoopDepth::new(4).expect("depth")));
        let mut policy = BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Ask);
        Profile::new_with_model(
            "home",
            "owner",
            "Home",
            vec!["read_note".to_string()],
            Some(model),
        )
        .expect("profile")
        .with_offline_only(true)
        .with_prompt("Say the note.")
        .with_persona("A quiet clerk.")
        .with_policy(policy)
    }

    #[test]
    fn the_view_holds_kind_name_loop_depth_and_endpoint_url() {
        let view = view_for(&saved_profile(), "http://127.0.0.1:11434/");
        assert_eq!(view.kind, "ollama");
        assert_eq!(view.name, "llama3");
        assert_eq!(view.loop_depth, Some(4));
        assert_eq!(view.endpoint_url, "http://127.0.0.1:11434/");
        assert_eq!(LOCAL_KINDS, ["ollama", "llama_cpp"]);
    }

    #[test]
    fn a_missing_model_leaves_the_picker_fields_empty() {
        let profile = Profile::new("home", "owner", "Home", Vec::new()).expect("profile");
        let view = view_for(&profile, "");
        assert!(view.kind.is_empty());
        assert!(view.name.is_empty());
        assert_eq!(view.loop_depth, None);
        assert!(view.endpoint_url.is_empty());
    }

    #[test]
    fn parse_accepts_the_two_local_kinds_and_refuses_a_hosted_kind() {
        let ollama = parse_local_model("ollama", "llama3", "4").expect("ollama");
        assert_eq!(ollama.kind, LocalKind::Ollama);
        assert_eq!(ollama.loop_depth.map(LoopDepth::get), Some(4));
        let llama = parse_local_model("llama_cpp", "local", "").expect("llama");
        assert_eq!(llama.kind, LocalKind::LlamaCpp);
        assert_eq!(llama.loop_depth, None);
        assert!(parse_local_model("openai", "gpt", "").is_err());
        assert!(parse_local_model("anthropic", "claude", "").is_err());
        assert!(parse_local_model("ollama", "bad name", "").is_err());
        assert!(parse_local_model("ollama", "llama3", "9").is_err());
    }

    #[test]
    fn the_profile_write_keeps_prompt_persona_policy_and_offline_only() {
        let saved = saved_profile();
        let model = parse_local_model("llama_cpp", "local", "2").expect("model");
        let next = profile_with_model(&saved, model).expect("write");
        assert_eq!(next.model().expect("model").kind, LocalKind::LlamaCpp);
        assert_eq!(next.model().expect("model").name, "local");
        assert_eq!(
            next.model().expect("model").loop_depth.map(LoopDepth::get),
            Some(2)
        );
        assert!(next.offline_only());
        assert_eq!(next.prompt(), "Say the note.");
        assert_eq!(next.persona(), "A quiet clerk.");
        assert_eq!(next.policy().get("read_note"), Some(&Rule::Ask));
        assert_eq!(next.tools(), saved.tools());
        assert_eq!(next.name(), "Home");
    }

    #[test]
    fn the_store_urls_pass_the_pr50_loopback_parser() {
        assert!(url_is_loopback(DEFAULT_OLLAMA_URL));
        assert!(url_is_loopback(&format!("{DEFAULT_OLLAMA_URL}/")));
        assert!(url_is_loopback(DEFAULT_LLAMA_URL));
        assert!(url_is_loopback(&format!("{DEFAULT_LLAMA_URL}/")));
        assert!(endpoint_allowed("http://127.0.0.1:11434/", true).is_ok());
        assert!(endpoint_allowed("http://127.0.0.1:8080/", true).is_ok());
        assert!(url_is_loopback("https://127.0.0.1:11434/"));
        assert!(endpoint_allowed("https://127.0.0.1:11434/", true).is_err());
        assert!(endpoint_allowed("http://example.com:11434/", false).is_err());
        assert!(endpoint_allowed("http://localhost:11434/", true).is_err());
        assert!(endpoint_allowed("http://127.0.0.1:9/", true).is_err());
    }
}
