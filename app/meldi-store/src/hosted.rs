// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Hosted profile store. The store keeps a key name. It does not keep a key value.
//! This module does not open a password store.
//! The later merge re-exports these items.

use std::path::Path;

use meldi_core::hosted_profile::{parse_hosted_model, HostedKind, HostedModelRef};
use meldi_core::keystore::KeyName;
use meldi_core::{saved_profile_id_ok, Profile, ProfileStore};

/// True when the text is a frozen hosted kind.
pub fn hosted_kind_ok(kind: &str) -> bool {
    HostedKind::parse(kind).is_some()
}

/// True when the text is a frozen key name.
pub fn key_name_ok(name: &str) -> bool {
    KeyName::parse(name).is_ok()
}

/// Write a hosted model on one saved profile. Refuse offline only.
pub fn save_hosted_model(
    owner_dir: &Path,
    id: &str,
    model: &HostedModelRef,
) -> Result<(), &'static str> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed");
    }
    let checked = HostedModelRef::new(model.kind, &model.name, model.key_name.as_str())
        .ok_or("the hosted model is not allowed")?;
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let saved = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    if saved.offline_only() {
        return Err("this profile stays on this computer");
    }
    let profile = saved
        .clone()
        .with_hosted_model(Some(checked))
        .map_err(|_| "the hosted model is not allowed")?
        .with_saved_controls(&saved);
    store
        .save(&profile, None, None)
        .map_err(|_| "the hosted model was not saved")?;
    Ok(())
}

/// Read the hosted model from one saved profile.
pub fn read_hosted_model(
    owner_dir: &Path,
    id: &str,
) -> Result<Option<HostedModelRef>, &'static str> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed");
    }
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let saved = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    Ok(saved.hosted_model().cloned())
}

/// Parse picker fields into a hosted model. Bedrock is refused.
pub fn parse_store_hosted(kind: &str, name: &str, key_name: &str) -> Option<HostedModelRef> {
    parse_hosted_model(kind, name, key_name)
}

/// True when the saved profile may take a hosted call.
pub fn hosted_profile_ready(profile: &Profile) -> bool {
    profile.hosted_ready()
}

#[cfg(test)]
mod tests {
    use super::{
        hosted_kind_ok, hosted_profile_ready, key_name_ok, parse_store_hosted, read_hosted_model,
        save_hosted_model,
    };
    use meldi_core::hosted_profile::{HostedKind, HostedModelRef};
    use meldi_core::{Profile, ProfileStore};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch() -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-hosted-store-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("dir");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn seed(root: &std::path::Path, offline_only: bool) {
        let profile = Profile::new("home", "local-owner", "Home", vec!["read_note".to_string()])
            .expect("profile")
            .with_offline_only(offline_only)
            .with_prompt("Say the note.")
            .with_persona("A quiet clerk.");
        let mut store = ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
    }

    #[test]
    fn store_accepts_hosted_kinds_and_key_names_only() {
        assert!(hosted_kind_ok("openai"));
        assert!(hosted_kind_ok("anthropic"));
        assert!(!hosted_kind_ok("bedrock"));
        assert!(!hosted_kind_ok("ollama"));
        assert!(key_name_ok("openai/home"));
        assert!(!key_name_ok("openai"));
    }

    #[test]
    fn a_hosted_save_writes_kind_name_and_key_name() {
        let root = scratch();
        seed(&root, false);
        let model =
            HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "openai/home").expect("model");
        save_hosted_model(&root, "home", &model).expect("save");
        let loaded = read_hosted_model(&root, "home")
            .expect("read")
            .expect("hosted");
        assert_eq!(loaded, model);
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert_eq!(profile.prompt(), "Say the note.");
        assert_eq!(profile.persona(), "A quiet clerk.");
        assert!(hosted_profile_ready(&profile));
        let latest = store.latest("home").expect("latest after save");
        let bytes = std::fs::read(
            root.join("profiles")
                .join("home")
                .join("versions")
                .join(latest.id().to_string())
                .join("profile.json"),
        )
        .expect("profile bytes");
        let text = String::from_utf8(bytes).expect("utf8");
        assert!(text.contains("\"key_name\":\"openai/home\""));
        assert!(!text.contains("api_key"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_offline_only_profile_is_not_saved_as_hosted_ready() {
        let root = scratch();
        seed(&root, true);
        let model =
            HostedModelRef::new(HostedKind::OpenAi, "gpt-test", "openai/home").expect("model");
        assert_eq!(
            save_hosted_model(&root, "home", &model),
            Err("this profile stays on this computer")
        );
        assert!(read_hosted_model(&root, "home").expect("read").is_none());
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert!(!hosted_profile_ready(&profile));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bedrock_and_a_secret_value_are_refused() {
        assert!(parse_store_hosted("bedrock", "bedrock-test", "openai/home").is_none());
        assert!(parse_store_hosted("openai", "gpt-test", "not-a-key-name").is_none());
        assert!(parse_store_hosted("openai", "gpt-test", "openai/home").is_some());
    }
}
