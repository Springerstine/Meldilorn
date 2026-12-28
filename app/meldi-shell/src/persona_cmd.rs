// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Save prompt and persona as a new profile version.
//! The page reads `UiPort`. This module writes through the profile store.
//! The audit row holds no prompt text, no persona text, and no secret.
//! The later merge wires `save_persona` in `main.rs`, `build.rs`, and the capability list.

use std::path::Path;

use meldi_core::{
    read_profile_id_ok, saved_profile_id_ok, text_ok, AuditPort, AuditRow, Outcome, PersonaView,
    Profile, ProfileStore, StoreError,
};
use meldi_store::FileAudit;

/// Shell command that saves the prompt and persona.
pub const SAVE_COMMAND: &str = "save_persona";

/// Read the prompt and persona for one saved profile.
/// A missing field is empty text.
pub fn load_view(owner_dir: &Path, id: &str) -> Result<PersonaView, String> {
    if !read_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let profile = load_profile(owner_dir, id)?;
    Ok(PersonaView {
        prompt: profile.prompt().to_string(),
        persona: profile.persona().to_string(),
    })
}

/// Save the prompt and persona. The save writes a new profile version.
/// Other saved fields stay.
pub fn save_persona(owner_dir: &Path, id: &str, prompt: &str, persona: &str) -> Result<(), String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    if !text_ok(prompt) || !text_ok(persona) {
        return Err("the prompt or persona text is not allowed".to_string());
    }
    let current = load_profile(owner_dir, id)?;
    let next = current.with_prompt(prompt).with_persona(persona);
    let allow = save_row(&next, Outcome::Allow);
    append_audit(owner_dir, allow)?;
    let store_result = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())
        .and_then(|mut store| {
            store
                .save(&next, None, None)
                .map(|_| ())
                .map_err(save_store_error)
        });
    if let Err(err) = store_result {
        let deny = save_row(&next, Outcome::Deny);
        append_audit(owner_dir, deny)?;
        return Err(err);
    }
    clear_held(owner_dir, id);
    Ok(())
}

fn clear_held(owner_dir: &Path, id: &str) {
    #[cfg(any(test, feature = "shell"))]
    crate::demo::clear_pending_for(owner_dir, id);
    #[cfg(not(any(test, feature = "shell")))]
    {
        let _ = (owner_dir, id);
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

fn save_row(profile: &Profile, outcome: Outcome) -> AuditRow {
    match profile.model() {
        Some(model) => {
            let mut row =
                AuditRow::profile_save(profile.owner_id(), profile.id(), model.kind, &model.name);
            if outcome == Outcome::Deny {
                row = AuditRow::profile_save_denied(
                    profile.owner_id(),
                    profile.id(),
                    model.kind,
                    &model.name,
                );
            }
            row
        }
        None => AuditRow::workflow_event(profile.owner_id(), outcome, "profile-save"),
    }
}

fn append_audit(owner_dir: &Path, row: AuditRow) -> Result<(), String> {
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    audit
        .append(row)
        .map_err(|_| "the audit row was not written".to_string())
}

fn save_store_error(err: StoreError) -> String {
    match err {
        StoreError::OutsideEdit => "an outside edit stops this save".to_string(),
        StoreError::BadId => "the profile id is not allowed".to_string(),
        StoreError::Codec => "the profile lock is not allowed".to_string(),
        _ => "the profile was not saved".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{load_view, save_persona, SAVE_COMMAND};
    use crate::demo::{
        copy_profile, export_saved_profile, import_saved_profile, save_profile_flag,
    };
    use meldi_core::{ProfileStore, Rule};
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn private_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("{prefix}-{nanos}"));
        fs::create_dir_all(&root).expect("root");
        let mut perms = fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn seed(root: &Path) {
        save_profile_flag(
            root,
            "home",
            "Home",
            "ollama",
            "llama3",
            None,
            "read_note",
            true,
        )
        .expect("seed");
    }

    fn latest(root: &Path, id: &str) -> meldi_core::Profile {
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let version = store.latest(id).expect("latest");
        store.profile_at(id, version.id()).expect("load")
    }

    #[test]
    fn missing_prompt_and_persona_load_as_empty() {
        let root = private_dir("meldi-persona-empty");
        seed(&root);
        let view = load_view(&root, "home").expect("view");
        assert_eq!(view.prompt, "");
        assert_eq!(view.persona, "");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_writes_a_new_version_and_keeps_other_fields() {
        let root = private_dir("meldi-persona-save");
        seed(&root);
        let mut store = ProfileStore::open(&root.join("profiles")).expect("store");
        let first = latest(&root, "home");
        let mut policy = BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Ask);
        store
            .save(&first.with_policy(policy), None, None)
            .expect("policy");
        save_persona(&root, "home", "Ask first.", "Careful.").expect("save");
        let after = latest(&root, "home");
        assert_eq!(after.prompt(), "Ask first.");
        assert_eq!(after.persona(), "Careful.");
        assert!(after.offline_only());
        assert_eq!(after.policy().get("read_note"), Some(&Rule::Ask));
        assert_eq!(after.tools(), ["read_note".to_string()]);
        assert_eq!(after.model().expect("model").name, "llama3");
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        assert!(store.latest("home").expect("latest").id() >= 3);
        let view = load_view(&root, "home").expect("view");
        assert_eq!(view.prompt, "Ask first.");
        assert_eq!(view.persona, "Careful.");
        assert_eq!(SAVE_COMMAND, "save_persona");
        let audit = fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(!audit.contains("Ask first."));
        assert!(!audit.contains("Careful."));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_export_import_and_a_page_save_keep_prompt_and_persona() {
        let root = private_dir("meldi-persona-keep");
        seed(&root);
        save_persona(&root, "home", "Ask first.", "Careful.").expect("save");
        copy_profile(&root, "home", "away").expect("copy");
        let copied = latest(&root, "away");
        assert_eq!(copied.prompt(), "Ask first.");
        assert_eq!(copied.persona(), "Careful.");
        let exported = export_saved_profile(&root, "home").expect("export");
        assert!(exported.contains("\"prompt\":\"Ask first.\""));
        assert!(exported.contains("\"persona\":\"Careful.\""));
        let other = private_dir("meldi-persona-import");
        import_saved_profile(&other, &exported).expect("import");
        let imported = latest(&other, "home");
        assert_eq!(imported.prompt(), "Ask first.");
        assert_eq!(imported.persona(), "Careful.");
        save_profile_flag(
            &root,
            "home",
            "Home",
            "ollama",
            "llama3",
            None,
            "read_note",
            true,
        )
        .expect("page");
        let after = latest(&root, "home");
        assert_eq!(after.prompt(), "Ask first.");
        assert_eq!(after.persona(), "Careful.");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&other);
    }

    #[test]
    fn a_bad_id_is_refused() {
        let root = private_dir("meldi-persona-bad");
        seed(&root);
        assert!(save_persona(&root, "../home", "Ask first.", "Careful.").is_err());
        assert!(load_view(&root, "../home").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_nul_or_control_in_prompt_or_persona_is_refused() {
        let root = private_dir("meldi-persona-text");
        seed(&root);
        assert!(save_persona(&root, "home", "bad\0text", "Careful.").is_err());
        assert!(save_persona(&root, "home", "Ask first.", "bad\u{0008}text").is_err());
        let after = latest(&root, "home");
        assert_eq!(after.prompt(), "");
        assert_eq!(after.persona(), "");
        let _ = fs::remove_dir_all(&root);
    }
}
