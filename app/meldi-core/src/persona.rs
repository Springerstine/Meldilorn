// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Prompt and persona text for the editor.
//! Missing text is empty. The encoder writes both fields.
//! This module stores no secret and writes no log.
//! The later merge re-exports these helpers from `lib.rs`.

use crate::profile::Profile;
use crate::ui::PersonaView;

/// Saved prompt and persona text is at most 64 KiB.
pub const TEXT_CAP: usize = 64 * 1024;

/// Missing prompt or persona text is empty.
pub fn text_or_empty(text: Option<&str>) -> &str {
    text.unwrap_or("")
}

/// Accept text within the byte cap. Reject NUL and other disallowed controls.
/// Tab, line feed, and carriage return stay allowed.
pub fn text_ok(text: &str) -> bool {
    if text.len() > TEXT_CAP {
        return false;
    }
    text.chars()
        .all(|ch| ch != '\0' && (ch == '\n' || ch == '\t' || ch == '\r' || !ch.is_control()))
}

/// Build the editor view from a loaded profile.
/// An old file with no prompt or persona already loads as empty text.
pub fn view_for(profile: &Profile) -> PersonaView {
    PersonaView {
        prompt: profile.prompt().to_string(),
        persona: profile.persona().to_string(),
    }
}

/// Return the same profile with the prompt and persona text set.
/// Other fields stay. Empty text is allowed.
/// The caller checks `text_ok` before this write.
pub fn with_text(profile: Profile, prompt: &str, persona: &str) -> Profile {
    profile.with_prompt(prompt).with_persona(persona)
}

#[cfg(test)]
mod tests {
    use super::{text_or_empty, view_for, with_text};
    use crate::profile::{export_profile, import_profile, Profile, ProfileStore};
    use crate::safety::{AuditPort, AuditRow, Rule};
    use crate::share::owner_id_from_bytes;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Rec;

    impl AuditPort for Rec {
        fn append(&mut self, _row: AuditRow) -> Result<(), crate::safety::AuditError> {
            Ok(())
        }
    }

    fn sample() -> Profile {
        Profile::new("home", "owner", "Home", vec!["read_note".to_string()]).expect("profile")
    }

    fn scratch() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-persona-{nanos}"));
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn missing_text_is_empty() {
        assert_eq!(text_or_empty(None), "");
        assert_eq!(text_or_empty(Some("")), "");
        assert_eq!(text_or_empty(Some("Ask first.")), "Ask first.");
        let view = view_for(&sample());
        assert_eq!(view.prompt, "");
        assert_eq!(view.persona, "");
    }

    #[test]
    fn view_holds_prompt_and_persona() {
        let profile = with_text(sample(), "Ask first.", "Careful.");
        let view = view_for(&profile);
        assert_eq!(view.prompt, "Ask first.");
        assert_eq!(view.persona, "Careful.");
        assert_eq!(profile.tools(), ["read_note".to_string()]);
    }

    #[test]
    fn with_text_keeps_policy_and_other_fields() {
        let mut policy = BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Ask);
        let profile = sample()
            .with_offline_only(true)
            .with_policy(policy)
            .with_prompt("old prompt")
            .with_persona("old persona");
        let next = with_text(profile, "Ask first.", "Careful.");
        assert_eq!(next.prompt(), "Ask first.");
        assert_eq!(next.persona(), "Careful.");
        assert!(next.offline_only());
        assert_eq!(next.policy().get("read_note"), Some(&Rule::Ask));
        assert_eq!(next.name(), "Home");
    }

    #[test]
    fn save_copy_export_and_import_keep_prompt_and_persona() {
        let root = scratch();
        let mut store = ProfileStore::open(&root).expect("store");
        let mut policy = BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Ask);
        let profile = with_text(sample().with_policy(policy), "Ask first.", "Careful.");
        store.save(&profile, None, None).expect("save");
        let loaded = store.profile_at("home", 1).expect("load");
        assert_eq!(loaded.prompt(), "Ask first.");
        assert_eq!(loaded.persona(), "Careful.");
        store.copy("home", "away").expect("copy");
        let copied = store.profile_at("away", 1).expect("copy load");
        assert_eq!(copied.prompt(), "Ask first.");
        assert_eq!(copied.persona(), "Careful.");
        let local = owner_id_from_bytes(&[3u8; 16]);
        let exported_profile = Profile::new("home", &local, "Home", vec!["read_note".to_string()])
            .expect("export profile")
            .with_prompt(loaded.prompt())
            .with_persona(loaded.persona())
            .with_policy(loaded.policy().clone());
        let bytes = export_profile(&exported_profile, &[], &[], &[]).expect("export");
        let text = String::from_utf8(bytes.clone()).expect("utf8");
        assert!(text.contains("\"prompt\":\"Ask first.\""));
        assert!(text.contains("\"persona\":\"Careful.\""));
        let other = [9u8; 16];
        let mut audit = Rec;
        let imported = import_profile(&bytes, &other, &[], &mut audit).expect("import");
        assert_eq!(imported.profile.prompt(), "Ask first.");
        assert_eq!(imported.profile.persona(), "Careful.");
        let old = br#"{"schema_version":0,"profile_id":"home","owner_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Home","tools":["read_note"],"secret_names":[],"modules":[]}"#;
        let old_loaded = crate::profile::check_imported_profile(old, &other, &[]).expect("old");
        assert_eq!(old_loaded.profile.prompt(), "");
        assert_eq!(old_loaded.profile.persona(), "");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn text_ok_rejects_nul_controls_and_a_long_value() {
        assert!(super::text_ok("Ask first.\nCareful."));
        assert!(!super::text_ok("bad\0text"));
        assert!(!super::text_ok("bad\u{0008}text"));
        let long = "x".repeat(super::TEXT_CAP + 1);
        assert!(!super::text_ok(&long));
        assert!(super::text_ok(&"x".repeat(super::TEXT_CAP)));
    }
}
