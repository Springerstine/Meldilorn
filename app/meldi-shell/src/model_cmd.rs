// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Model picker commands. Saves stay in the shell.
//! The rewrite path calls `LocalEndpointConfig::rewrite` only.
//! This module does not store or log a secret.
//! The later merge calls these commands from `main.rs`.

use std::path::Path;

use meldi_core::{
    allow_model_call, saved_profile_id_ok, url_is_loopback, AuditPort, AuditRow, LocalKind,
    LoopDepth, ModelPickerView, ModelRef, Profile, ProfileStore,
};
use meldi_store::{FileAudit, LocalEndpointConfig, DEFAULT_PORTS};

#[cfg_attr(not(test), allow(dead_code))]
const OWNER_ID: &str = "local-owner";

/// Read the local picker view for one saved profile.
pub fn read_model_picker(owner_dir: &Path, id: &str) -> Result<ModelPickerView, String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let profile = load_profile(owner_dir, id)?;
    let endpoint_url = match LocalEndpointConfig::open(owner_dir) {
        Ok(endpoint) => endpoint.url().to_string(),
        Err(_) => String::new(),
    };
    Ok(view_from_profile(&profile, &endpoint_url))
}

/// Write `ModelRef` on the profile. Rewrite the endpoint file only through `rewrite`.
pub fn save_model_picker(
    owner_dir: &Path,
    id: &str,
    kind: &str,
    name: &str,
    loop_depth: &str,
    endpoint_url: &str,
) -> Result<(), String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let saved = load_profile(owner_dir, id)?;
    let model = parse_local_model(kind, name, loop_depth)?;
    let rewrite_url = checked_rewrite_url(endpoint_url, saved.offline_only())?;
    let profile = profile_with_model(&saved, model)?;
    let previous = if rewrite_url.is_some() {
        LocalEndpointConfig::open(owner_dir)
            .ok()
            .map(|endpoint| endpoint.url().to_string())
    } else {
        None
    };
    if let Some(url) = rewrite_url.as_deref() {
        LocalEndpointConfig::rewrite(owner_dir, url)
            .map_err(|_| "the local model endpoint is not allowed".to_string())?;
    }
    if let Err(err) = write_profile(owner_dir, &profile) {
        if let Some(url) = previous.as_deref() {
            let _ = LocalEndpointConfig::rewrite(owner_dir, url);
        }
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

fn view_from_profile(profile: &Profile, endpoint_url: &str) -> ModelPickerView {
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

fn parse_local_model(kind: &str, name: &str, loop_depth: &str) -> Result<ModelRef, String> {
    let kind = LocalKind::parse(kind).ok_or("the model kind is not known")?;
    let depth = LoopDepth::parse_field(loop_depth).map_err(|err| err.to_string())?;
    ModelRef::new(kind, name)
        .map(|model| model.with_loop_depth(depth))
        .ok_or_else(|| "the model name is not allowed".to_string())
}

fn checked_rewrite_url(endpoint_url: &str, offline_only: bool) -> Result<Option<String>, String> {
    let url = endpoint_url.trim();
    if url.is_empty() {
        return Ok(None);
    }
    let loopback = url_is_loopback(url);
    if !loopback {
        return Err("the local model endpoint is not allowed".to_string());
    }
    if allow_model_call(offline_only, loopback).is_err() {
        return Err("this profile stays on this computer".to_string());
    }
    LocalEndpointConfig::parse(url, &DEFAULT_PORTS)
        .map_err(|_| "the local model endpoint is not allowed".to_string())?;
    Ok(Some(url.to_string()))
}

fn profile_with_model(saved: &Profile, model: ModelRef) -> Result<Profile, String> {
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
    .map_err(|_| "the profile was not accepted".to_string())
}

fn write_profile(owner_dir: &Path, profile: &Profile) -> Result<(), String> {
    let saved = profile.model().ok_or("the profile has no model")?;
    let row = AuditRow::profile_save(profile.owner_id(), profile.id(), saved.kind, &saved.name);
    append_audit(owner_dir, row)?;
    let store_result = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())
        .and_then(|mut store| {
            store
                .save(profile, None, None)
                .map(|_| ())
                .map_err(|_| "the profile was not saved".to_string())
        });
    if let Err(err) = store_result {
        let deny = AuditRow::profile_save_denied(
            profile.owner_id(),
            profile.id(),
            saved.kind,
            &saved.name,
        );
        append_audit(owner_dir, deny)?;
        return Err(err);
    }
    Ok(())
}

fn append_audit(owner_dir: &Path, row: AuditRow) -> Result<(), String> {
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    audit
        .append(row)
        .map_err(|_| "the audit row was not written".to_string())
}

#[cfg(test)]
mod tests {
    use super::{read_model_picker, save_model_picker, OWNER_ID};
    use meldi_core::{LocalKind, ModelRef, Profile, ProfileStore};
    use meldi_store::LocalEndpointConfig;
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
        let root = std::env::temp_dir().join(format!("meldi-model-picker-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("dir");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn seed(root: &std::path::Path) {
        let model = ModelRef::new(LocalKind::Ollama, "llama3").expect("name");
        let profile = Profile::new_with_model(
            "home",
            OWNER_ID,
            "Home",
            vec!["read_note".to_string()],
            Some(model),
        )
        .expect("profile")
        .with_offline_only(true)
        .with_prompt("Say the note.")
        .with_persona("A quiet clerk.");
        let mut store = ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
        LocalEndpointConfig::write(root, "http://127.0.0.1:11434").expect("endpoint");
    }

    #[test]
    fn the_picker_reads_kind_name_loop_depth_and_endpoint_url() {
        let root = scratch();
        seed(&root);
        let view = read_model_picker(&root, "home").expect("read");
        assert_eq!(view.kind, "ollama");
        assert_eq!(view.name, "llama3");
        assert_eq!(view.loop_depth, None);
        assert_eq!(view.endpoint_url, "http://127.0.0.1:11434/");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_save_writes_model_ref_and_rewrites_the_other_default_port() {
        let root = scratch();
        seed(&root);
        save_model_picker(
            &root,
            "home",
            "llama_cpp",
            "local",
            "2",
            "http://127.0.0.1:8080",
        )
        .expect("save");
        let view = read_model_picker(&root, "home").expect("read");
        assert_eq!(view.kind, "llama_cpp");
        assert_eq!(view.name, "local");
        assert_eq!(view.loop_depth, Some(2));
        assert_eq!(view.endpoint_url, "http://127.0.0.1:8080/");
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert_eq!(profile.prompt(), "Say the note.");
        assert_eq!(profile.persona(), "A quiet clerk.");
        assert!(profile.offline_only());
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("profile-save"));
        assert!(!audit.contains("api_key"));
        assert!(!audit.contains("secret"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bad_endpoint_url_is_refused_and_the_file_stays() {
        let root = scratch();
        seed(&root);
        assert!(save_model_picker(
            &root,
            "home",
            "ollama",
            "llama3",
            "",
            "https://127.0.0.1:11434/",
        )
        .is_err());
        assert!(
            save_model_picker(&root, "home", "ollama", "llama3", "", "http://127.0.0.1:9/",)
                .is_err()
        );
        assert_eq!(
            LocalEndpointConfig::open(&root).expect("open").url(),
            "http://127.0.0.1:11434/"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_hosted_kind_is_refused() {
        let root = scratch();
        seed(&root);
        assert!(save_model_picker(&root, "home", "openai", "gpt", "", "").is_err());
        let view = read_model_picker(&root, "home").expect("read");
        assert_eq!(view.kind, "ollama");
        let _ = std::fs::remove_dir_all(&root);
    }
}
