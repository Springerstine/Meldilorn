// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted shell commands. Saves stay in the shell.
//! This module does not open a socket. It does not store a secret.

use std::path::Path;

use meldi_core::hosted_profile::parse_hosted_model;
use meldi_core::{saved_profile_id_ok, AuditPort, AuditRow, Outcome, Profile, ProfileStore};
use meldi_store::FileAudit;

/// One hosted picker view. The key name is shown. The key is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedPickerView {
    pub kind: String,
    pub name: String,
    pub key_name: String,
    pub ready: bool,
}

/// True when the hosted commands can save a profile.
pub fn hosted_commands_ready() -> bool {
    true
}

/// Read the hosted picker for one saved profile.
pub fn read_hosted_picker(owner_dir: &Path, id: &str) -> Result<HostedPickerView, String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let profile = load_profile(owner_dir, id)?;
    Ok(view_from_profile(&profile))
}

/// Write kind, name, and key name on the profile. Refuse offline only.
pub fn save_hosted_picker(
    owner_dir: &Path,
    id: &str,
    kind: &str,
    name: &str,
    key_name: &str,
) -> Result<(), String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let saved = load_profile(owner_dir, id)?;
    if saved.offline_only() {
        audit_hosted_save(owner_dir, &saved, Outcome::Deny, kind, key_name)?;
        return Err("this profile stays on this computer".to_string());
    }
    let model = parse_hosted_model(kind, name, key_name)
        .ok_or_else(|| "the hosted model is not allowed".to_string())?;
    let profile = saved
        .clone()
        .with_hosted_model(Some(model))
        .map_err(|_| "the hosted model is not allowed".to_string())?
        .with_saved_controls(&saved);
    write_profile(owner_dir, &profile)?;
    clear_held(owner_dir, id);
    audit_hosted_save(owner_dir, &profile, Outcome::Allow, kind, key_name)?;
    Ok(())
}

fn audit_hosted_save(
    owner_dir: &Path,
    profile: &Profile,
    outcome: Outcome,
    kind: &str,
    key_name: &str,
) -> Result<(), String> {
    let row = AuditRow::hosted_event(
        profile.owner_id(),
        profile.id(),
        outcome,
        "hosted-save",
        kind,
        key_name,
    );
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    audit
        .append(row)
        .map_err(|_| "the audit row was not written".to_string())
}

fn clear_held(owner_dir: &Path, id: &str) {
    #[cfg(any(test, feature = "shell"))]
    crate::demo::clear_pending_for(owner_dir, id);
    #[cfg(not(any(test, feature = "shell")))]
    {
        let _ = (owner_dir, id);
    }
}

fn view_from_profile(profile: &Profile) -> HostedPickerView {
    match profile.hosted_model() {
        Some(model) => HostedPickerView {
            kind: model.kind.as_str().to_string(),
            name: model.name.clone(),
            key_name: model.key_name.as_str().to_string(),
            ready: profile.hosted_ready(),
        },
        None => HostedPickerView {
            kind: String::new(),
            name: String::new(),
            key_name: String::new(),
            ready: false,
        },
    }
}

fn load_profile(owner_dir: &Path, id: &str) -> Result<Profile, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store
        .latest(id)
        .map_err(|_| "the profile was not found".to_string())?;
    store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read".to_string())
}

fn write_profile(owner_dir: &Path, profile: &Profile) -> Result<(), String> {
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    store
        .save(profile, None, None)
        .map(|_| ())
        .map_err(|_| "the hosted model was not saved".to_string())
}

/// Encode one hosted view as JSON. The key name is present. A key value is not.
pub fn hosted_view_json(view: &HostedPickerView) -> String {
    format!(
        "{{\"kind\":{},\"name\":{},\"key_name\":{},\"ready\":{}}}",
        json_string(&view.kind),
        json_string(&view.name),
        json_string(&view.key_name),
        if view.ready { "true" } else { "false" }
    )
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::{hosted_commands_ready, hosted_view_json, read_hosted_picker, save_hosted_picker};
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
        let root = std::env::temp_dir().join(format!("meldi-hosted-cmd-{nanos}-{n}"));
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
    fn hosted_commands_are_ready_to_save_a_key_name() {
        assert!(hosted_commands_ready());
    }

    #[test]
    fn a_hosted_save_keeps_prompt_persona_and_the_key_name() {
        let root = scratch();
        seed(&root, false);
        save_hosted_picker(&root, "home", "openai", "gpt-test", "openai/home").expect("save");
        let view = read_hosted_picker(&root, "home").expect("read");
        assert_eq!(view.kind, "openai");
        assert_eq!(view.name, "gpt-test");
        assert_eq!(view.key_name, "openai/home");
        assert!(view.ready);
        let json = hosted_view_json(&view);
        assert!(json.contains("openai/home"));
        assert!(!json.contains("api_key"));
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert_eq!(profile.prompt(), "Say the note.");
        assert_eq!(profile.persona(), "A quiet clerk.");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("hosted-save"));
        assert!(audit.contains("openai/home"));
        assert!(!audit.contains("hidden-bytes-xyz"));
        assert!(!audit.contains("api_key"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_offline_only_profile_is_not_saved_as_ready() {
        let root = scratch();
        seed(&root, true);
        assert_eq!(
            save_hosted_picker(&root, "home", "openai", "gpt-test", "openai/home"),
            Err("this profile stays on this computer".to_string())
        );
        let view = read_hosted_picker(&root, "home").expect("read");
        assert!(!view.ready);
        assert!(view.key_name.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bedrock_is_refused() {
        let root = scratch();
        seed(&root, false);
        assert!(
            save_hosted_picker(&root, "home", "bedrock", "bedrock-test", "openai/home").is_err()
        );
        let view = read_hosted_picker(&root, "home").expect("read");
        assert!(view.kind.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
