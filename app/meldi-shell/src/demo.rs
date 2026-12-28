// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile commands and the loopback listener.
//! The bearer token and the cert pin stay in this process.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use meldi_core::{
    allow_hosted_call, allow_model_call, allow_profile_run, check_imported_profile, check_pin,
    export_profile, owner_id_from_bytes, parse_scope_name, pin_module, read_profile_id_ok,
    resume_tool_loop, run_tool_loop, saved_profile_id_ok, tool_is_local, url_is_loopback,
    AuditPort, AuditRow, ClientError, HostedClientError, HostedModelPort, HostedModelRef,
    HostedTarget, LocalAnswer, LocalKind, LocalModelPort, LocalTarget, LoopDepthAudit,
    LoopDepthStatus, LoopError, LoopResult, MemoryMode, ModelRef, ModelRunNote, Outcome,
    PauseToken, PolicyPort, Profile, ProfileStore, Rule, SafetyProfile, SaveChoice, ShareChoice,
    ShareGate, ShareParts, StoreError, ToolDeny, ToolHost, WorkflowGraph, DECIDE_LATER,
    END_WITH_NO_COPY, GIVE_A_COPY, LIST_NOTES_CAP, PAYLOAD_CAP, TOOL_OUTPUT_CAP,
    TURN_SHARING_BACK_ON,
};
use meldi_keystore::OsKeystore;
#[cfg(test)]
use meldi_local::health_is_pq;
use meldi_local::{read_answer_text, HostedClient, ListenError, LocalClient, LoopbackListener};
use meldi_store::{FileAudit, LocalEndpointConfig};
use std::io::Read;
use std::sync::Mutex as HostedErrorSlot;

const OWNER_ID: &str = "local-owner";

/// The prompt cap matches the local response body cap. 16 MiB.
const PROMPT_CAP: usize = 16 * 1024 * 1024;

/// The running listener and the owner directory.
pub struct Demo {
    owner_dir: PathBuf,
    listener: Arc<Mutex<Option<LoopbackListener>>>,
    server: Mutex<Option<JoinHandle<()>>>,
}

impl Demo {
    pub fn owner_dir(&self) -> &Path {
        &self.owner_dir
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.with_listener(|listener| listener.port())
            .expect("listener")
    }

    #[cfg(test)]
    pub fn bearer_hex(&self) -> String {
        self.with_listener(|listener| listener.bearer_hex())
            .expect("listener")
    }

    #[cfg(test)]
    pub fn pin_hex(&self) -> String {
        self.with_listener(|listener| listener.pin_hex().to_string())
            .expect("listener")
    }

    #[cfg(test)]
    fn with_listener<T>(&self, body: impl FnOnce(&LoopbackListener) -> T) -> Option<T> {
        self.listener
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(body))
    }

    pub fn start_at(owner_dir: &Path) -> Result<Self, String> {
        meldi_store::ensure_owner_dir(owner_dir)
            .map_err(|_| "the owner directory was not accepted")?;
        let port = free_port()?;
        let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl")).map_err(|_| "audit")?;
        let listener =
            LoopbackListener::start(owner_dir, port, OWNER_ID, &mut audit).map_err(listen_text)?;
        let background = listener.clone();
        let held = Arc::new(Mutex::new(Some(listener)));
        let release = Arc::clone(&held);
        let audit_path = owner_dir.join("audit.jsonl");
        let server = std::thread::spawn(move || {
            serve_loop(background, audit_path);
            release_listener(&release);
        });
        Ok(Self {
            owner_dir: owner_dir.to_path_buf(),
            listener: held,
            server: Mutex::new(Some(server)),
        })
    }

    pub fn shutdown(&self) {
        if let Ok(guard) = self.listener.lock() {
            if let Some(listener) = guard.as_ref() {
                listener.stop();
            }
        }
        if let Ok(mut slot) = self.server.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
        release_listener(&self.listener);
    }

    #[cfg(test)]
    pub fn health_ok(&self) -> bool {
        health_is_pq(self.port(), &self.bearer_hex(), &self.pin_hex()).unwrap_or(false)
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn release_listener(slot: &Mutex<Option<LoopbackListener>>) {
    if let Ok(mut guard) = slot.lock() {
        if let Some(listener) = guard.take() {
            listener.stop();
            drop(listener);
        }
    }
}

fn serve_loop(listener: LoopbackListener, audit_path: PathBuf) {
    loop {
        let mut audit = match FileAudit::open(&audit_path) {
            Ok(audit) => audit,
            Err(_) => break,
        };
        if let Err(ListenError::Stopped) = listener.serve_one(OWNER_ID, &mut audit) {
            break;
        }
    }
}

/// The three starter templates. The text is fixed.
pub fn list_templates() -> String {
    let mut out = String::from("[");
    for (index, template) in meldi_core::starter_templates().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        push_json(&mut out, template.id);
        out.push_str(",\"name\":");
        push_json(&mut out, template.name);
        out.push_str(",\"help\":");
        push_json(&mut out, template.help);
        out.push('}');
    }
    out.push(']');
    out
}

/// Export one saved profile. The text has no secret value.
pub fn export_saved_profile(owner_dir: &Path, id: &str) -> Result<String, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store
        .latest(id)
        .map_err(|_| "the profile was not found".to_string())?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read".to_string())?;
    let memory =
        meldi_store::open(owner_dir).map_err(|_| "the owner id was not read".to_string())?;
    let owner = meldi_core::owner_id_from_bytes(memory.owner_id());
    let exported = Profile::new_with_model(
        profile.id(),
        &owner,
        profile.name(),
        profile.tools().to_vec(),
        profile.model().cloned(),
    )
    .map_err(|_| "the profile was not exported".to_string())?
    .with_offline_only(profile.offline_only())
    .with_saved_controls(&profile);
    let pins = store
        .pins(id)
        .map_err(|_| "the profile was not exported".to_string())?;
    let bytes = export_profile(&exported, &pins, &[], &[])
        .map_err(|_| "the profile was not exported".to_string())?;
    String::from_utf8(bytes).map_err(|_| "the profile was not exported".to_string())
}

/// Import one profile. An existing profile id is refused.
pub fn import_saved_profile(owner_dir: &Path, bundle: &str) -> Result<(), String> {
    let memory =
        meldi_store::open(owner_dir).map_err(|_| "the owner id was not read".to_string())?;
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    let local_owner = owner_id_from_bytes(memory.owner_id());
    let imported = match check_imported_profile(bundle.as_bytes(), memory.owner_id(), &[]) {
        Ok(imported) => imported,
        Err(_) => {
            return deny_import(&mut audit, &local_owner, "the profile was not imported");
        }
    };
    if !imported.secret_names.is_empty() {
        return deny_import(
            &mut audit,
            imported.profile.owner_id(),
            "the profile carries secret names",
        );
    }
    let mut store = match ProfileStore::open(&owner_dir.join("profiles")) {
        Ok(store) => store,
        Err(_) => {
            return deny_import(
                &mut audit,
                imported.profile.owner_id(),
                "the profile store did not open",
            );
        }
    };
    match store.latest(imported.profile.id()) {
        Ok(_) => {
            return deny_import(
                &mut audit,
                imported.profile.owner_id(),
                "the profile is already saved",
            );
        }
        Err(StoreError::UnknownProfile) => {}
        Err(_) => {
            return deny_import(
                &mut audit,
                imported.profile.owner_id(),
                "the profile was not read",
            );
        }
    }
    let allow = AuditRow::profile_import(imported.profile.owner_id(), Outcome::Allow);
    audit
        .append(allow)
        .map_err(|_| "the audit row was not written".to_string())?;
    if store
        .save_with_pins(&imported.profile, &imported.modules, None, None)
        .is_err()
    {
        return deny_import(
            &mut audit,
            imported.profile.owner_id(),
            "the profile was not saved",
        );
    }
    Ok(())
}

fn deny_import(audit: &mut FileAudit, owner_id: &str, text: &str) -> Result<(), String> {
    let deny = AuditRow::profile_import(owner_id, Outcome::Deny);
    audit
        .append(deny)
        .map_err(|_| "the audit row was not written".to_string())?;
    Err(text.to_string())
}

/// Pin one module file for a saved profile. The file is `modules/<module id>`.
pub fn pin_saved_module(
    owner_dir: &Path,
    id: &str,
    module_id: &str,
    version: &str,
) -> Result<(), String> {
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store
        .latest(id)
        .map_err(|_| "the profile was not found".to_string())?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read".to_string())?;
    let bytes = read_module_bytes(owner_dir, module_id)?;
    let pin = pin_module(module_id, version, &bytes)
        .map_err(|_| "the module was not pinned".to_string())?;
    let mut pins = store
        .pins(id)
        .map_err(|_| "the profile was not read".to_string())?;
    pins.retain(|item| item.id() != module_id);
    pins.push(pin);
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "module-pin");
    append_audit(owner_dir, allow)?;
    if store.save_with_pins(&profile, &pins, None, None).is_err() {
        let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "module-pin");
        append_audit(owner_dir, deny)?;
        return Err("the module was not pinned".to_string());
    }
    Ok(())
}

fn read_module_bytes(owner_dir: &Path, module_id: &str) -> Result<Vec<u8>, String> {
    if module_id.is_empty()
        || module_id.contains('/')
        || module_id.contains('\\')
        || module_id.contains(':')
        || module_id.starts_with('.')
    {
        return Err("the module was not pinned".to_string());
    }
    let modules = owner_dir.join("modules");
    let dir_meta =
        std::fs::symlink_metadata(&modules).map_err(|_| "the module was not pinned".to_string())?;
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return Err("the module was not pinned".to_string());
    }
    let path = modules.join(module_id);
    let mut file = open_note(&path).map_err(|_| "the module was not pinned".to_string())?;
    let meta = file
        .metadata()
        .map_err(|_| "the module was not pinned".to_string())?;
    if !meta.is_file() {
        return Err("the module was not pinned".to_string());
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take((PAYLOAD_CAP + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "the module was not pinned".to_string())?;
    if bytes.len() > PAYLOAD_CAP {
        return Err("the module was not pinned".to_string());
    }
    Ok(bytes)
}

fn check_saved_pins(owner_dir: &Path, id: &str) -> Result<(), String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let pins = store.pins(id).map_err(|err| match err {
        StoreError::Codec => "the profile lock is not allowed".to_string(),
        _ => "the profile was not read".to_string(),
    })?;
    for pin in &pins {
        let bytes = read_module_bytes(owner_dir, pin.id())
            .map_err(|_| "the module pin does not match".to_string())?;
        check_pin(&pins, pin.id(), pin.version(), &bytes)
            .map_err(|_| "the module pin does not match".to_string())?;
    }
    Ok(())
}

/// Save one starter profile. The profile id is the template id.
pub fn start_from_template(owner_dir: &Path, template_id: &str) -> Result<(), String> {
    let Some(template) = meldi_core::starter_templates()
        .iter()
        .find(|item| item.id == template_id)
    else {
        return Err("the template was not found".to_string());
    };
    let profile = Profile::new(template.id, OWNER_ID, template.name, Vec::new())
        .map_err(|_| "the profile was not accepted".to_string())?;
    if let Ok(store) = ProfileStore::open(&owner_dir.join("profiles")) {
        match store.latest(profile.id()) {
            Ok(_) => return Err("the starter is already saved".to_string()),
            Err(StoreError::UnknownProfile) => {}
            Err(_) => return Err("the profile was not read".to_string()),
        }
    }
    let row = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "template-start");
    append_audit(owner_dir, row)?;
    let store_result = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())
        .and_then(|mut store| {
            store
                .save(&profile, None, None)
                .map(|_| ())
                .map_err(|_| "the profile was not saved".to_string())
        });
    if let Err(err) = store_result {
        let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "template-start");
        append_audit(owner_dir, deny)?;
        return Err(err);
    }
    Ok(())
}

/// List the saved versions of one profile. The list has no profile bytes.
pub fn list_versions(owner_dir: &Path, id: &str) -> Result<String, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let versions = store.history(id).map_err(version_read_error)?;
    let mut out = String::from("[");
    for (index, version) in versions.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"version\":");
        out.push_str(&version.id().to_string());
        out.push_str(",\"timestamp\":");
        out.push_str(&version.timestamp().to_string());
        out.push_str(",\"note\":");
        match version.note() {
            Some(note) => push_json(&mut out, note),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push(']');
    Ok(out)
}

/// Name each tool that differs between two versions.
pub fn diff_versions(
    owner_dir: &Path,
    id: &str,
    from_version: &str,
    to_version: &str,
) -> Result<String, String> {
    let from = parse_version(from_version)?;
    let to = parse_version(to_version)?;
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let diff = store.diff(id, from, to).map_err(version_read_error)?;
    Ok(diff.to_string())
}

/// Restore an earlier version as a new version. Later versions stay.
pub fn rollback_profile(owner_dir: &Path, id: &str, version: &str) -> Result<bool, String> {
    let version = parse_version(version)?;
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store.latest(id).map_err(version_read_error)?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read".to_string())?;
    let old = store
        .profile_at(id, version)
        .map_err(|_| "the profile was not read".to_string())?;
    let kept = profile.offline_only() && !old.offline_only();
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "profile-rollback");
    append_audit(owner_dir, allow)?;
    if store.rollback(id, version, None).is_err() {
        let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "profile-rollback");
        append_audit(owner_dir, deny)?;
        return Err(rollback_error(&store, id, version));
    }
    clear_pending_for(owner_dir, id);
    Ok(kept)
}

/// Copy one profile to a new id. The copy keeps the pins.
pub fn copy_profile(owner_dir: &Path, from_id: &str, to_id: &str) -> Result<(), String> {
    if !saved_profile_id_ok(to_id) {
        return Err("the profile id is not allowed".to_string());
    }
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store.latest(from_id).map_err(version_read_error)?;
    let profile = store
        .profile_at(from_id, latest.id())
        .map_err(|_| "the profile was not read".to_string())?;
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "profile-copy");
    append_audit(owner_dir, allow)?;
    match store.copy(from_id, to_id) {
        Ok(_) => Ok(()),
        Err(err) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "profile-copy");
            append_audit(owner_dir, deny)?;
            Err(copy_error(err))
        }
    }
}

fn parse_version(text: &str) -> Result<u64, String> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("the version is not allowed".to_string());
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err("the version is not allowed".to_string());
    }
    let version = text
        .parse::<u64>()
        .map_err(|_| "the version is not allowed".to_string())?;
    if version == 0 {
        return Err("the version is not allowed".to_string());
    }
    Ok(version)
}

fn version_read_error(err: StoreError) -> String {
    match err {
        StoreError::Codec => "the profile lock is not allowed".to_string(),
        StoreError::UnknownProfile => "the profile was not found".to_string(),
        StoreError::UnknownVersion => "the version is not in the profile".to_string(),
        _ => "the profile was not read".to_string(),
    }
}

fn rollback_error(store: &ProfileStore, id: &str, version: u64) -> String {
    match store.history(id) {
        Ok(versions) if versions.iter().any(|item| item.id() == version) => {
            "an outside edit stops this save".to_string()
        }
        Ok(_) => "the version is not in the profile".to_string(),
        Err(err) => version_read_error(err),
    }
}

fn copy_error(err: StoreError) -> String {
    match err {
        StoreError::SameId => "the copy uses the same profile id".to_string(),
        StoreError::ProfileExists => "the profile is already saved".to_string(),
        StoreError::BadId => "the profile id is not allowed".to_string(),
        StoreError::Codec => "the profile lock is not allowed".to_string(),
        _ => "the profile was not copied".to_string(),
    }
}

pub fn list_profiles(owner_dir: &Path) -> Result<String, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let rows = store.list().map_err(|_| "the profile list failed")?;
    let mut out = String::from("[");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let (kind, model, depth) = match &row.model {
            Some(model) => (model.kind.as_str(), model.name.as_str(), model.loop_depth),
            None => ("", "", None),
        };
        out.push_str("{\"id\":");
        push_json(&mut out, &row.id);
        out.push_str(",\"name\":");
        push_json(&mut out, &row.name);
        out.push_str(",\"kind\":");
        push_json(&mut out, kind);
        out.push_str(",\"model\":");
        push_json(&mut out, model);
        out.push_str(",\"version\":");
        out.push_str(&row.version.to_string());
        out.push_str(",\"loop_depth\":");
        match depth {
            Some(depth) => out.push_str(&depth.get().to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"offline_only\":");
        out.push_str(if row.offline_only { "true" } else { "false" });
        out.push_str(",\"needs_network\":[");
        for (need_index, name) in row.needs_network.iter().enumerate() {
            if need_index > 0 {
                out.push(',');
            }
            push_json(&mut out, name);
        }
        out.push_str("]}");
    }
    out.push(']');
    Ok(out)
}

#[cfg(test)]
pub fn save_profile(
    owner_dir: &Path,
    id: &str,
    name: &str,
    kind: &str,
    model_name: &str,
    loop_depth: Option<meldi_core::LoopDepth>,
    tools: &str,
) -> Result<(), String> {
    save_profile_flag(
        owner_dir, id, name, kind, model_name, loop_depth, tools, false,
    )
}

/// Save a profile and the offline-only flag.
#[allow(clippy::too_many_arguments)]
pub fn save_profile_flag(
    owner_dir: &Path,
    id: &str,
    name: &str,
    kind: &str,
    model_name: &str,
    loop_depth: Option<meldi_core::LoopDepth>,
    tools: &str,
    offline_only: bool,
) -> Result<(), String> {
    save_profile_choice(
        owner_dir,
        PageSave {
            id,
            name,
            kind,
            model_name,
            loop_depth,
            tools,
            save_choice: "",
            copy_id: "",
            offline_only,
        },
    )
}

/// One page save. An empty choice is a normal save.
pub struct PageSave<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: &'a str,
    pub model_name: &'a str,
    pub loop_depth: Option<meldi_core::LoopDepth>,
    pub tools: &'a str,
    pub save_choice: &'a str,
    pub copy_id: &'a str,
    pub offline_only: bool,
}

/// Save a profile. An empty choice is a normal save. The three labels resolve an outside edit.
pub fn save_profile_choice(owner_dir: &Path, request: PageSave<'_>) -> Result<(), String> {
    let kind = LocalKind::parse(request.kind).ok_or("the model kind is not known")?;
    let model = ModelRef::new(kind, request.model_name)
        .ok_or("the model name is not allowed")?
        .with_loop_depth(request.loop_depth);
    let tools = parse_tools(request.tools)?;
    if !saved_profile_id_ok(request.id) {
        return Err("the profile id is not allowed".to_string());
    }
    let choice = parse_save_choice(request.save_choice, request.copy_id)?;
    let mut profile =
        Profile::new_with_model(request.id, OWNER_ID, request.name, tools, Some(model))
            .map_err(|_| "the profile was not accepted")?
            .with_offline_only(request.offline_only);
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    match store.latest(request.id) {
        Ok(latest) => {
            let saved = store
                .profile_at(request.id, latest.id())
                .map_err(|_| "the profile was not read".to_string())?;
            profile = profile.with_saved_controls(&saved);
        }
        Err(StoreError::UnknownProfile) => {}
        Err(_) => return Err("the profile was not read".to_string()),
    }
    let saved = profile.model().ok_or("the profile has no model")?;
    let row = AuditRow::profile_save(profile.owner_id(), profile.id(), saved.kind, &saved.name);
    append_audit(owner_dir, row)?;
    let store_result = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())
        .and_then(|mut store| {
            store
                .save(&profile, None, choice)
                .map(|_| ())
                .map_err(save_store_error)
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
    clear_pending_for(owner_dir, request.id);
    if !request.copy_id.is_empty() {
        clear_pending_for(owner_dir, request.copy_id);
    }
    Ok(())
}

fn parse_save_choice<'a>(
    save_choice: &str,
    copy_id: &'a str,
) -> Result<Option<SaveChoice<'a>>, String> {
    match save_choice {
        "" => Ok(None),
        "Keep mine" => Ok(Some(SaveChoice::KeepMine)),
        "Keep theirs" => Ok(Some(SaveChoice::KeepTheirs)),
        "Save as copy" => {
            if !saved_profile_id_ok(copy_id) {
                return Err("the profile id is not allowed".to_string());
            }
            Ok(Some(SaveChoice::SaveAsCopy { new_id: copy_id }))
        }
        _ => Err("the save choice is not allowed".to_string()),
    }
}

fn save_store_error(err: StoreError) -> String {
    match err {
        StoreError::OutsideEdit => "an outside edit stops this save".to_string(),
        StoreError::SameId => "the copy uses the same profile id".to_string(),
        StoreError::ProfileExists => "the profile is already saved".to_string(),
        StoreError::BadId => "the profile id is not allowed".to_string(),
        StoreError::Codec => "the profile lock is not allowed".to_string(),
        StoreError::ChoiceNeedsEdit => "a save choice needs an outside edit".to_string(),
        _ => "the profile was not saved".to_string(),
    }
}

fn parse_memory_mode(mode: &str) -> Result<MemoryMode, String> {
    match mode {
        "none" => Ok(MemoryMode::None),
        "session" => Ok(MemoryMode::Session),
        "long-term" => Ok(MemoryMode::LongTerm),
        _ => Err("the memory mode is not allowed".to_string()),
    }
}

fn memory_mode_text(mode: MemoryMode) -> &'static str {
    match mode {
        MemoryMode::None => "none",
        MemoryMode::Session => "session",
        MemoryMode::LongTerm => "long-term",
    }
}

fn open_memory(owner_dir: &Path) -> Result<meldi_core::MemoryStore, String> {
    meldi_store::open(owner_dir).map_err(|_| "the memory store did not open".to_string())
}

fn require_saved_profile(owner_dir: &Path, id: &str) -> Result<Profile, String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    load_profile(owner_dir, id)
}

fn require_readable_profile(owner_dir: &Path, id: &str) -> Result<Profile, String> {
    if !read_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    load_profile(owner_dir, id)
}

fn load_profile(owner_dir: &Path, id: &str) -> Result<Profile, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store
        .latest(id)
        .map_err(|_| "the profile was not found".to_string())?;
    store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not found".to_string())
}

/// Read the memory mode of one saved profile. A missing mode is an empty string.
pub fn memory_mode(owner_dir: &Path, id: &str) -> Result<String, String> {
    require_readable_profile(owner_dir, id)?;
    let store = open_memory(owner_dir)?;
    match store.mode(id) {
        Ok(Some(mode)) => Ok(memory_mode_text(mode).to_string()),
        Ok(None) => Ok(String::new()),
        Err(_) => Err("the memory mode was not read".to_string()),
    }
}

/// Save none, session, or long-term for one saved profile.
pub fn set_memory_mode(owner_dir: &Path, id: &str, mode: &str) -> Result<(), String> {
    let parsed = parse_memory_mode(mode)?;
    let profile = require_readable_profile(owner_dir, id)?;
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "memory-mode");
    append_audit(owner_dir, allow)?;
    let mut store = match open_memory(owner_dir) {
        Ok(store) => store,
        Err(err) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "memory-mode");
            append_audit(owner_dir, deny)?;
            return Err(err);
        }
    };
    if store.set_mode(id, parsed).is_err() {
        let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "memory-mode");
        append_audit(owner_dir, deny)?;
        return Err("the memory mode was not saved".to_string());
    }
    Ok(())
}

fn share_name_ok(id: &str) -> bool {
    saved_profile_id_ok(id) && parse_scope_name(id).is_ok()
}

fn local_owner(owner_dir: &Path) -> Result<([u8; 16], String), String> {
    let memory = open_memory(owner_dir)?;
    let bytes = *memory.owner_id();
    Ok((bytes, owner_id_from_bytes(&bytes)))
}

fn share_audit(owner_dir: &Path) -> Result<FileAudit, String> {
    FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())
}

fn load_live_gate(owner_dir: &Path) -> Result<Option<ShareGate>, String> {
    let path = owner_dir.join("share-state");
    if !path.exists() {
        return Ok(None);
    }
    let audit = share_audit(owner_dir)?;
    match meldi_store::load_share_gate(owner_dir, Box::new(audit)) {
        Ok(gate) => Ok(Some(gate)),
        Err(_) => Err("the share was not read".to_string()),
    }
}

fn save_gate(owner_dir: &Path, gate: &ShareGate) -> Result<(), String> {
    let bytes = gate
        .to_bytes()
        .map_err(|_| "the share was not saved".to_string())?;
    meldi_store::save_share_state(owner_dir, &bytes)
        .map_err(|_| "the share was not saved".to_string())
}

fn share_json(state: &str, source: &str, receiver: &str, scope: &str) -> String {
    let mut out = String::from("{\"state\":");
    push_json(&mut out, state);
    if state != "none" {
        out.push_str(",\"source\":");
        push_json(&mut out, source);
        out.push_str(",\"receiver\":");
        push_json(&mut out, receiver);
        out.push_str(",\"scope\":");
        push_json(&mut out, scope);
    }
    out.push('}');
    out
}

/// Read the share for one source profile. A missing share is `none`.
pub fn share_status(owner_dir: &Path, id: &str) -> Result<String, String> {
    require_saved_profile(owner_dir, id)?;
    let Some(mut gate) = load_live_gate(owner_dir)? else {
        return Ok(share_json("none", "", "", ""));
    };
    if gate.source_id() != id {
        return Ok(share_json("none", "", "", ""));
    }
    if gate.pending_open() {
        let owner = gate.owner_id().to_string();
        gate.open_again(&owner)
            .map_err(|_| "the share was not read".to_string())?;
        save_gate(owner_dir, &gate)?;
        return Ok(share_json(
            "pending",
            gate.source_id(),
            gate.first_receiver_id(),
            gate.shared_scope(),
        ));
    }
    if gate.share_is_live() {
        return Ok(share_json(
            "live",
            gate.source_id(),
            gate.first_receiver_id(),
            gate.shared_scope(),
        ));
    }
    Ok(share_json("none", "", "", ""))
}

/// Start one share after confirm `yes`.
pub fn start_share(
    owner_dir: &Path,
    id: &str,
    receiver_id: &str,
    scope: &str,
    confirm: &str,
) -> Result<(), String> {
    if confirm != "yes" {
        return Err("sharing needs a confirm".to_string());
    }
    if !share_name_ok(id) || !share_name_ok(receiver_id) {
        return Err("the profile id is not allowed".to_string());
    }
    if id == receiver_id {
        return Err("a profile cannot share with itself".to_string());
    }
    if parse_scope_name(scope).is_err() {
        return Err("the scope name is not allowed".to_string());
    }
    require_saved_profile(owner_dir, id)?;
    require_saved_profile(owner_dir, receiver_id)?;
    if let Some(gate) = load_live_gate(owner_dir)? {
        if gate.share_is_live() || gate.pending_open() {
            return Err("sharing is already on".to_string());
        }
    }
    let (owner_bytes, owner_hex) = local_owner(owner_dir)?;
    let audit = share_audit(owner_dir)?;
    let mut gate = ShareGate::new(
        ShareParts {
            owner: owner_bytes,
            source_profile: id.to_string(),
            scope: scope.to_string(),
        },
        Box::new(audit),
    )
    .map_err(|_| "the share was not saved".to_string())?;
    gate.add_receiver(&owner_hex, receiver_id, &owner_bytes)
        .map_err(|_| "the share was not saved".to_string())?;
    gate.approve(&owner_hex, receiver_id, &owner_bytes)
        .map_err(|_| "the share was not saved".to_string())?;
    save_gate(owner_dir, &gate)
}

/// Turn sharing off. There is no second confirm.
pub fn turn_off_share(owner_dir: &Path, id: &str) -> Result<(), String> {
    require_saved_profile(owner_dir, id)?;
    let Some(mut gate) = load_live_gate(owner_dir)? else {
        return Err("sharing is not on".to_string());
    };
    if gate.source_id() != id || !gate.share_is_live() {
        return Err("sharing is not on".to_string());
    }
    let owner = gate.owner_id().to_string();
    gate.turn_off(&owner)
        .map_err(|_| "the share was not saved".to_string())?;
    save_gate(owner_dir, &gate)
}

fn parse_share_choice(choice: &str) -> Result<ShareChoice, String> {
    match choice {
        GIVE_A_COPY => Ok(ShareChoice::Keep),
        END_WITH_NO_COPY => Ok(ShareChoice::Delete),
        TURN_SHARING_BACK_ON => Ok(ShareChoice::Cancel),
        DECIDE_LATER => Ok(ShareChoice::NoAnswer),
        _ => Err("the share choice is not allowed".to_string()),
    }
}

/// List stored notes for one saved profile. Session notes are not stored.
pub fn list_memory(owner_dir: &Path, id: &str) -> Result<String, String> {
    stored_notes_json(
        owner_dir,
        id,
        "memory-view",
        "the stored notes were not read",
    )
}

/// Export stored notes for one saved profile. The text matches the list.
pub fn export_memory(owner_dir: &Path, id: &str) -> Result<String, String> {
    stored_notes_json(
        owner_dir,
        id,
        "memory-export",
        "the stored notes were not exported",
    )
}

/// Delete stored notes for one saved profile. The memory mode stays.
pub fn delete_memory(owner_dir: &Path, id: &str) -> Result<(), String> {
    let profile = require_readable_profile(owner_dir, id)?;
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, "memory-delete");
    append_audit(owner_dir, allow)?;
    let mut store = match open_memory(owner_dir) {
        Ok(store) => store,
        Err(err) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "memory-delete");
            append_audit(owner_dir, deny)?;
            return Err(err);
        }
    };
    if store.delete_stored(id).is_err() {
        let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, "memory-delete");
        append_audit(owner_dir, deny)?;
        return Err("the stored notes were not deleted".to_string());
    }
    Ok(())
}

fn stored_notes_json(
    owner_dir: &Path,
    id: &str,
    action: &'static str,
    fail: &'static str,
) -> Result<String, String> {
    let profile = require_readable_profile(owner_dir, id)?;
    let allow = AuditRow::workflow_event(profile.owner_id(), Outcome::Allow, action);
    append_audit(owner_dir, allow)?;
    let store = match open_memory(owner_dir) {
        Ok(store) => store,
        Err(_) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, action);
            append_audit(owner_dir, deny)?;
            return Err(fail.to_string());
        }
    };
    let rows = match store.stored_rows(id) {
        Ok(rows) => rows,
        Err(_) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, action);
            append_audit(owner_dir, deny)?;
            return Err(fail.to_string());
        }
    };
    match encode_notes(&rows) {
        Ok(text) => Ok(text),
        Err(_) => {
            let deny = AuditRow::workflow_event(profile.owner_id(), Outcome::Deny, action);
            append_audit(owner_dir, deny)?;
            Err(fail.to_string())
        }
    }
}

fn encode_notes(rows: &[meldi_core::MemoryRow]) -> Result<String, String> {
    let mut out = String::from("{\"notes\":[");
    for (index, row) in rows.iter().enumerate() {
        let text = std::str::from_utf8(row.bytes()).map_err(|_| "utf8".to_string())?;
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"scope\":");
        push_json(&mut out, row.scope_name());
        out.push_str(",\"text\":");
        push_json(&mut out, text);
        out.push('}');
    }
    out.push_str("]}");
    Ok(out)
}

/// Apply one turn-off label.
pub fn choose_share(owner_dir: &Path, id: &str, choice: &str) -> Result<(), String> {
    require_saved_profile(owner_dir, id)?;
    let parsed = parse_share_choice(choice)?;
    let Some(mut gate) = load_live_gate(owner_dir)? else {
        return Err("sharing is not on".to_string());
    };
    if gate.source_id() != id || !gate.pending_open() {
        return Err("sharing is not on".to_string());
    }
    let owner = gate.owner_id().to_string();
    gate.choose(&owner, parsed)
        .map_err(|_| "the share was not saved".to_string())?;
    save_gate(owner_dir, &gate)
}

pub struct ProfileRun {
    pub text: String,
    pub loop_status: LoopDepthAudit,
    pub pause_tool: Option<String>,
    pub pause_input: Option<String>,
}

impl std::fmt::Debug for ProfileRun {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProfileRun")
            .field("text", &"<redacted>")
            .field("loop_status", &self.loop_status)
            .field("pause_tool", &self.pause_tool)
            .field("pause_input", &"<redacted>")
            .finish()
    }
}

fn answered(text: String, status: LoopDepthAudit) -> ProfileRun {
    ProfileRun {
        text,
        loop_status: status,
        pause_tool: None,
        pause_input: None,
    }
}

fn paused_run(token: &PauseToken) -> ProfileRun {
    ProfileRun {
        text: String::new(),
        loop_status: LoopDepthAudit::Failed,
        pause_tool: Some(token.tool().to_string()),
        pause_input: Some(token.shown_input().to_string()),
    }
}

fn clear_pause(owner_dir: &Path) {
    if let Ok(mut slot) = pending().lock() {
        if slot
            .as_ref()
            .is_some_and(|held| held.owner.as_path() == owner_dir)
        {
            *slot = None;
        }
    }
}

pub fn run_profile(owner_dir: &Path, id: &str, prompt: &str) -> Result<ProfileRun, String> {
    reject_long_prompt(prompt)?;
    if profile_has_hosted(owner_dir, id)? {
        return run_hosted_loaded(owner_dir, id, prompt);
    }
    let endpoint = LocalEndpointConfig::open(owner_dir)
        .map_err(|_| "the local model endpoint was not read")?;
    run_loaded(owner_dir, id, prompt, &endpoint)
}

/// A test may pass one ephemeral port. Product `run_profile` uses 11434 and 8080.
#[cfg(test)]
pub fn run_profile_allowing(
    owner_dir: &Path,
    id: &str,
    prompt: &str,
    ports: &[u16],
) -> Result<ProfileRun, String> {
    reject_long_prompt(prompt)?;
    if profile_has_hosted(owner_dir, id)? {
        return run_hosted_loaded(owner_dir, id, prompt);
    }
    let endpoint = read_test_endpoint(owner_dir, ports)?;
    run_loaded(owner_dir, id, prompt, &endpoint)
}

fn run_loaded(
    owner_dir: &Path,
    id: &str,
    prompt: &str,
    endpoint: &LocalEndpointConfig,
) -> Result<ProfileRun, String> {
    clear_pause(owner_dir);
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    check_saved_pins(owner_dir, id)?;
    refuse_offline_network(owner_dir, &profile, endpoint.url())?;
    let model = profile.model().ok_or("the profile has no model")?;
    let client = LocalClient::with_timeout(Duration::from_secs(5))
        .map_err(|_| "the client was not built")?;
    let target = LocalTarget {
        base: endpoint.url(),
        kind: model.kind,
        model: &model.name,
        fallback_model: None,
        loop_depth: model.loop_depth,
        prompt,
    };
    let mut safety =
        SafetyProfile::new(profile.owner_id()).map_err(|_| "the profile was not read")?;
    let tool_names: Vec<&str> = profile.tools().iter().map(String::as_str).collect();
    for tool in &tool_names {
        safety
            .declare(tool)
            .map_err(|_| "the profile was not read".to_string())?;
    }
    let mut graph = meldi_core::start_loop(&tool_names)
        .map_err(|_| "the workflow was not started".to_string())?;
    let notes = Notes {
        root: owner_dir.join("notes"),
    };
    ensure_notes(&notes.root)?;
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    let plain = PlainModel {
        client: &client,
        kind: model.kind,
    };
    match run_tool_loop(
        meldi_core::LoopCall {
            model: &plain,
            tools: &notes,
            safety: &mut safety,
            audit: &mut audit,
            graph: &mut graph,
            target,
        },
        &ProfilePolicy(&profile),
    ) {
        Ok(LoopResult::Answer { text, status }) => match Ok::<String, ()>(text) {
            Ok(text) => {
                audit_model(
                    owner_dir,
                    &profile,
                    model.kind,
                    &model.name,
                    Outcome::Allow,
                    ModelRunNote {
                        prompt_bytes: prompt.len() as u64,
                        answer_bytes: text.len() as u64,
                        loop_depth: model.loop_depth,
                        loop_status: LoopDepthAudit::from_status(status),
                    },
                )?;
                Ok(answered(text, LoopDepthAudit::from_status(status)))
            }
            Err(_) => {
                audit_model(
                    owner_dir,
                    &profile,
                    model.kind,
                    &model.name,
                    Outcome::Deny,
                    ModelRunNote {
                        prompt_bytes: prompt.len() as u64,
                        answer_bytes: 0,
                        loop_depth: model.loop_depth,
                        loop_status: LoopDepthAudit::Failed,
                    },
                )?;
                Err("the model answer was not read".to_string())
            }
        },
        Ok(LoopResult::Paused { token }) => {
            let shown = paused_run(&token);
            *pending()
                .lock()
                .map_err(|_| "the workflow is paused".to_string())? = Some(Pending {
                owner: owner_dir.to_path_buf(),
                profile: id.to_string(),
                token,
                graph,
                safety,
                tools: profile.tools().to_vec(),
                policy: profile.policy().clone(),
            });
            Ok(shown)
        }
        Err(err) => {
            let status = if err == meldi_core::LoopError::Unsupported {
                LoopDepthAudit::Unsupported
            } else {
                LoopDepthAudit::Failed
            };
            audit_model(
                owner_dir,
                &profile,
                model.kind,
                &model.name,
                Outcome::Deny,
                ModelRunNote {
                    prompt_bytes: prompt.len() as u64,
                    answer_bytes: 0,
                    loop_depth: model.loop_depth,
                    loop_status: status,
                },
            )?;
            Err(err.to_string())
        }
    }
}

/// Run the tool the owner approved, then continue the paused loop.
/// Tests call `resume_profile_allowing`. The shell calls this function.
#[cfg(any(test, feature = "shell"))]
#[cfg_attr(not(feature = "shell"), allow(dead_code))]
pub fn resume_profile(owner_dir: &Path, id: &str) -> Result<ProfileRun, String> {
    if profile_has_hosted(owner_dir, id)? {
        return resume_hosted(owner_dir, id);
    }
    let endpoint = LocalEndpointConfig::open(owner_dir)
        .map_err(|_| "the local model endpoint was not read")?;
    resume_after_setup(owner_dir, id, &endpoint)
}

#[cfg(test)]
pub fn resume_profile_allowing(
    owner_dir: &Path,
    id: &str,
    ports: &[u16],
) -> Result<ProfileRun, String> {
    if profile_has_hosted(owner_dir, id)? {
        return resume_hosted(owner_dir, id);
    }
    let endpoint = read_test_endpoint(owner_dir, ports)?;
    resume_after_setup(owner_dir, id, &endpoint)
}

fn resume_after_setup(
    owner_dir: &Path,
    id: &str,
    endpoint: &LocalEndpointConfig,
) -> Result<ProfileRun, String> {
    check_pending(owner_dir, id)?;
    resume_held(owner_dir, id, endpoint)
}

fn check_pending(owner_dir: &Path, id: &str) -> Result<(), String> {
    let slot = pending()
        .lock()
        .map_err(|_| "no tool is waiting".to_string())?;
    let Some(held) = slot.as_ref() else {
        return Err("no tool is waiting".to_string());
    };
    if held.owner != owner_dir || held.profile != id {
        return Err("no tool is waiting".to_string());
    }
    Ok(())
}

fn load_resume_target(
    owner_dir: &Path,
    id: &str,
    endpoint: &LocalEndpointConfig,
) -> Result<(Profile, LocalClient), String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    check_saved_pins(owner_dir, id)?;
    refuse_offline_network(owner_dir, &profile, endpoint.url())?;
    if profile.model().is_none() {
        return Err("the profile has no model".to_string());
    }
    let client = LocalClient::with_timeout(Duration::from_secs(5))
        .map_err(|_| "the client was not built")?;
    let _ = endpoint.url();
    Ok((profile, client))
}

/// Clear the held pause. The tool does not run.
pub fn deny_profile(owner_dir: &Path, id: &str) -> Result<(), String> {
    let held = take_matching(owner_dir, id)?;
    let _ = held;
    if let Ok(store) = ProfileStore::open(&owner_dir.join("profiles")) {
        if let Ok(latest) = store.latest(id) {
            if let Ok(profile) = store.profile_at(id, latest.id()) {
                if let Some(model) = profile.model() {
                    let _ = audit_model(
                        owner_dir,
                        &profile,
                        model.kind,
                        &model.name,
                        Outcome::Deny,
                        ModelRunNote {
                            prompt_bytes: 0,
                            answer_bytes: 0,
                            loop_depth: model.loop_depth,
                            loop_status: LoopDepthAudit::Failed,
                        },
                    );
                }
            }
        }
    }
    Ok(())
}

fn take_matching(owner_dir: &Path, id: &str) -> Result<Pending, String> {
    let mut slot = pending()
        .lock()
        .map_err(|_| "no tool is waiting".to_string())?;
    let Some(held) = slot.as_ref() else {
        return Err("no tool is waiting".to_string());
    };
    if held.owner != owner_dir || held.profile != id {
        return Err("no tool is waiting".to_string());
    }
    slot.take().ok_or_else(|| "no tool is waiting".to_string())
}

fn resume_held(
    owner_dir: &Path,
    id: &str,
    endpoint: &LocalEndpointConfig,
) -> Result<ProfileRun, String> {
    // Load the profile and open the audit file before the pause leaves the slot.
    let (profile, client) = load_resume_target(owner_dir, id, endpoint)?;
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    let mut held = take_matching(owner_dir, id)?;
    if !held_matches_latest(&held, &profile) {
        return Err("the paused tool is not allowed".to_string());
    }
    let model = profile.model().ok_or("the profile has no model")?;
    let target = LocalTarget {
        base: endpoint.url(),
        kind: model.kind,
        model: &model.name,
        fallback_model: None,
        loop_depth: model.loop_depth,
        prompt: "",
    };
    let notes = Notes {
        root: owner_dir.join("notes"),
    };
    let plain = PlainModel {
        client: &client,
        kind: model.kind,
    };
    let prompt_bytes = 0;
    match resume_tool_loop(
        meldi_core::LoopCall {
            model: &plain,
            tools: &notes,
            safety: &mut held.safety,
            audit: &mut audit,
            graph: &mut held.graph,
            target,
        },
        &mut held.token,
        &ProfilePolicy(&profile),
    ) {
        Ok(LoopResult::Answer { text, status }) => {
            audit_model(
                owner_dir,
                &profile,
                model.kind,
                &model.name,
                Outcome::Allow,
                ModelRunNote {
                    prompt_bytes,
                    answer_bytes: text.len() as u64,
                    loop_depth: model.loop_depth,
                    loop_status: LoopDepthAudit::from_status(status),
                },
            )?;
            Ok(answered(text, LoopDepthAudit::from_status(status)))
        }
        Ok(LoopResult::Paused { token }) => {
            let shown = paused_run(&token);
            held.token = token;
            *pending()
                .lock()
                .map_err(|_| "the workflow is paused".to_string())? = Some(held);
            Ok(shown)
        }
        Err(err) => {
            let status = if err == LoopError::Unsupported {
                LoopDepthAudit::Unsupported
            } else {
                LoopDepthAudit::Failed
            };
            audit_model(
                owner_dir,
                &profile,
                model.kind,
                &model.name,
                Outcome::Deny,
                ModelRunNote {
                    prompt_bytes,
                    answer_bytes: 0,
                    loop_depth: model.loop_depth,
                    loop_status: status,
                },
            )?;
            Err(err.to_string())
        }
    }
}

struct Pending {
    owner: PathBuf,
    profile: String,
    token: PauseToken,
    graph: WorkflowGraph,
    safety: SafetyProfile,
    tools: Vec<String>,
    policy: std::collections::BTreeMap<String, Rule>,
}

struct ProfilePolicy<'a>(&'a Profile);

impl PolicyPort for ProfilePolicy<'_> {
    fn rule(&self, action: &str) -> Option<Rule> {
        Some(self.0.loop_rule(action))
    }
}

fn pending() -> &'static Mutex<Option<Pending>> {
    static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
    &PENDING
}

pub(crate) fn clear_pending_for(owner_dir: &Path, id: &str) {
    if let Ok(mut slot) = pending().lock() {
        if slot
            .as_ref()
            .is_some_and(|held| held.owner == owner_dir && held.profile == id)
        {
            *slot = None;
        }
    }
}

fn held_matches_latest(held: &Pending, profile: &Profile) -> bool {
    let tool = held.token.tool();
    if !tool_is_local(tool) {
        return false;
    }
    if !profile.tools().iter().any(|name| name == tool) {
        return false;
    }
    if profile.loop_rule(tool) == Rule::Deny {
        return false;
    }
    if held.tools != profile.tools() || held.policy != *profile.policy() {
        return false;
    }
    let latest: std::collections::BTreeSet<&str> =
        profile.tools().iter().map(String::as_str).collect();
    let declared: std::collections::BTreeSet<&str> =
        held.safety.declared().iter().map(String::as_str).collect();
    latest == declared
}

struct Notes {
    root: PathBuf,
}

impl ToolHost for Notes {
    fn run(&self, name: &str, input: &str) -> Result<String, ToolDeny> {
        match name {
            "list_notes" => list_notes(&self.root),
            "read_note" => read_note(&self.root, input),
            _ => Err(ToolDeny),
        }
    }
}

fn ensure_notes(root: &Path) -> Result<(), String> {
    if !root.exists() {
        create_notes_dir(root)?;
    }
    let meta = std::fs::symlink_metadata(root).map_err(|_| "the notes folder was not opened")?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("the notes folder was not opened".to_string());
    }
    Ok(())
}

fn create_notes_dir(root: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(root)
            .map_err(|_| "the notes folder was not opened".to_string())
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir(root).map_err(|_| "the notes folder was not opened".to_string())
    }
}

fn safe_note(name: &str) -> bool {
    meldi_core::note_name_ok(name)
}

fn read_note(root: &Path, name: &str) -> Result<String, ToolDeny> {
    if !safe_note(name) {
        return Err(ToolDeny);
    }
    let path = root.join(name);
    let mut file = open_note(&path)?;
    let meta = file.metadata().map_err(|_| ToolDeny)?;
    if !meta.is_file() {
        return Err(ToolDeny);
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take((TOOL_OUTPUT_CAP + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ToolDeny)?;
    if bytes.len() > TOOL_OUTPUT_CAP {
        return Err(ToolDeny);
    }
    String::from_utf8(bytes).map_err(|_| ToolDeny)
}

/// Open one note. On Unix the open does not follow a symlink, and a FIFO cannot hang it.
/// On a non-Unix host the read fails closed.
fn open_note(path: &Path) -> Result<std::fs::File, ToolDeny> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        options.custom_flags(note_open_flags());
        options.open(path).map_err(|_| ToolDeny)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(ToolDeny)
    }
}

#[cfg(all(unix, any(target_os = "linux", target_os = "android")))]
fn note_open_flags() -> i32 {
    // Linux x86 and x86_64: O_NOFOLLOW 0o400000, O_NONBLOCK 0o4000.
    // Linux arm, arm64, and powerpc: O_NOFOLLOW 0o100000.
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    {
        0o400000 | 0o4000
    }
    #[cfg(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    ))]
    {
        0o100000 | 0o4000
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )))]
    {
        compile_error!("O_NOFOLLOW is not verified for this Linux arch");
        0
    }
}

#[cfg(target_os = "macos")]
fn note_open_flags() -> i32 {
    0x100 | 0x4
}

#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_os = "macos"))
))]
fn note_open_flags() -> i32 {
    compile_error!("O_NOFOLLOW and O_NONBLOCK are not verified for this unix");
    0
}

fn list_notes(root: &Path) -> Result<String, ToolDeny> {
    let mut names = Vec::new();
    let entries = std::fs::read_dir(root).map_err(|_| ToolDeny)?;
    for entry in entries {
        if names.len() >= LIST_NOTES_CAP {
            break;
        }
        let entry = entry.map_err(|_| ToolDeny)?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !safe_note(name) {
            continue;
        }
        let meta = std::fs::symlink_metadata(entry.path()).map_err(|_| ToolDeny)?;
        if meta.file_type().is_symlink() || meta.is_dir() || !meta.is_file() {
            continue;
        }
        names.push(name.to_string());
    }
    names.sort();
    let text = names.join("\n");
    if text.len() > TOOL_OUTPUT_CAP {
        return Err(ToolDeny);
    }
    Ok(text)
}

fn parse_tools(raw: &str) -> Result<Vec<String>, String> {
    let mut tools = Vec::new();
    for part in raw.split(',') {
        let name = part.trim();
        if name.is_empty() {
            continue;
        }
        if name != "read_note" && name != "list_notes" {
            return Err("the tool name is not allowed".to_string());
        }
        if !tools.iter().any(|tool| tool == name) {
            tools.push(name.to_string());
        }
    }
    Ok(tools)
}

struct PlainModel<'a> {
    client: &'a LocalClient,
    kind: LocalKind,
}

impl LocalModelPort for PlainModel<'_> {
    fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
        let raw = LocalModelPort::complete(self.client, target)?;
        let text = read_answer_text(self.kind, &raw.text)?;
        Ok(LocalAnswer {
            text,
            used_fallback: raw.used_fallback,
            loop_depth_status: raw.loop_depth_status,
        })
    }
}

fn profile_has_hosted(owner_dir: &Path, id: &str) -> Result<bool, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    Ok(profile.hosted_model().is_some())
}

fn hosted_client(offline_only: bool) -> HostedClient {
    HostedClient::new()
        .with_store(Box::new(OsKeystore))
        .with_offline_only(offline_only)
}

fn map_hosted_error(err: HostedClientError) -> ClientError {
    match err {
        HostedClientError::TlsFailed => ClientError::TlsFailed,
        HostedClientError::ClassicalFallback => ClientError::TlsFailed,
        HostedClientError::BadAnswer => ClientError::BadAnswer,
        HostedClientError::OfflineOnly
        | HostedClientError::MissingKey
        | HostedClientError::Unreachable
        | HostedClientError::Stub => ClientError::Unreachable,
    }
}

fn hosted_error_text(err: HostedClientError) -> String {
    err.to_string()
}

struct HostedPlainModel<'a> {
    client: &'a HostedClient,
    hosted: &'a HostedModelRef,
    last_error: HostedErrorSlot<Option<HostedClientError>>,
}

impl LocalModelPort for HostedPlainModel<'_> {
    fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
        let hosted_target = HostedTarget {
            kind: self.hosted.kind,
            model: &self.hosted.name,
            key_name: self.hosted.key_name.as_str(),
            prompt: target.prompt,
        };
        match HostedModelPort::complete(self.client, &hosted_target) {
            Ok(answer) => Ok(LocalAnswer {
                text: answer.text,
                used_fallback: false,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            }),
            Err(err) => {
                if let Ok(mut slot) = self.last_error.lock() {
                    *slot = Some(err);
                }
                Err(map_hosted_error(err))
            }
        }
    }
}

fn take_hosted_error(model: &HostedPlainModel<'_>) -> Option<HostedClientError> {
    model
        .last_error
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

fn audit_hosted_run(
    owner_dir: &Path,
    profile: &Profile,
    hosted: &HostedModelRef,
    outcome: Outcome,
) -> Result<(), String> {
    let row = AuditRow::hosted_event(
        profile.owner_id(),
        profile.id(),
        outcome,
        "hosted-run",
        hosted.kind.as_str(),
        hosted.key_name.as_str(),
    );
    append_audit(owner_dir, row)
}

fn refuse_hosted_offline(owner_dir: &Path, profile: &Profile) -> Result<(), String> {
    if allow_hosted_call(profile.offline_only()).is_err() || !profile.hosted_ready() {
        let row = AuditRow::offline_network(profile.owner_id(), profile.id(), Outcome::Deny);
        append_audit(owner_dir, row)?;
        return Err("this profile stays on this computer".to_string());
    }
    Ok(())
}

fn run_hosted_loaded(owner_dir: &Path, id: &str, prompt: &str) -> Result<ProfileRun, String> {
    clear_pause(owner_dir);
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    check_saved_pins(owner_dir, id)?;
    refuse_hosted_offline(owner_dir, &profile)?;
    let hosted = profile
        .hosted_model()
        .ok_or("the profile has no model")?
        .clone();
    let client = hosted_client(profile.offline_only());
    let target = LocalTarget {
        base: "http://127.0.0.1:1/",
        kind: LocalKind::Ollama,
        model: &hosted.name,
        fallback_model: None,
        loop_depth: None,
        prompt,
    };
    let mut safety =
        SafetyProfile::new(profile.owner_id()).map_err(|_| "the profile was not read")?;
    let tool_names: Vec<&str> = profile.tools().iter().map(String::as_str).collect();
    for tool in &tool_names {
        safety
            .declare(tool)
            .map_err(|_| "the profile was not read".to_string())?;
    }
    let mut graph = meldi_core::start_loop(&tool_names)
        .map_err(|_| "the workflow was not started".to_string())?;
    let notes = Notes {
        root: owner_dir.join("notes"),
    };
    ensure_notes(&notes.root)?;
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    let plain = HostedPlainModel {
        client: &client,
        hosted: &hosted,
        last_error: HostedErrorSlot::new(None),
    };
    match run_tool_loop(
        meldi_core::LoopCall {
            model: &plain,
            tools: &notes,
            safety: &mut safety,
            audit: &mut audit,
            graph: &mut graph,
            target,
        },
        &ProfilePolicy(&profile),
    ) {
        Ok(LoopResult::Answer { text, status }) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Allow)?;
            Ok(answered(text, LoopDepthAudit::from_status(status)))
        }
        Ok(LoopResult::Paused { token }) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Allow)?;
            let shown = paused_run(&token);
            *pending()
                .lock()
                .map_err(|_| "the workflow is paused".to_string())? = Some(Pending {
                owner: owner_dir.to_path_buf(),
                profile: id.to_string(),
                token,
                graph,
                safety,
                tools: profile.tools().to_vec(),
                policy: profile.policy().clone(),
            });
            Ok(shown)
        }
        Err(err) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Deny)?;
            if let Some(hosted_err) = take_hosted_error(&plain) {
                return Err(hosted_error_text(hosted_err));
            }
            Err(err.to_string())
        }
    }
}

fn resume_hosted(owner_dir: &Path, id: &str) -> Result<ProfileRun, String> {
    check_pending(owner_dir, id)?;
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    check_saved_pins(owner_dir, id)?;
    refuse_hosted_offline(owner_dir, &profile)?;
    let hosted = profile
        .hosted_model()
        .ok_or("the profile has no model")?
        .clone();
    let client = hosted_client(profile.offline_only());
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    let mut held = take_matching(owner_dir, id)?;
    if !held_matches_latest(&held, &profile) {
        return Err("the paused tool is not allowed".to_string());
    }
    let target = LocalTarget {
        base: "http://127.0.0.1:1/",
        kind: LocalKind::Ollama,
        model: &hosted.name,
        fallback_model: None,
        loop_depth: None,
        prompt: "",
    };
    let notes = Notes {
        root: owner_dir.join("notes"),
    };
    let plain = HostedPlainModel {
        client: &client,
        hosted: &hosted,
        last_error: HostedErrorSlot::new(None),
    };
    match resume_tool_loop(
        meldi_core::LoopCall {
            model: &plain,
            tools: &notes,
            safety: &mut held.safety,
            audit: &mut audit,
            graph: &mut held.graph,
            target,
        },
        &mut held.token,
        &ProfilePolicy(&profile),
    ) {
        Ok(LoopResult::Answer { text, status }) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Allow)?;
            Ok(answered(text, LoopDepthAudit::from_status(status)))
        }
        Ok(LoopResult::Paused { token }) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Allow)?;
            let shown = paused_run(&token);
            *pending()
                .lock()
                .map_err(|_| "the workflow is paused".to_string())? = Some(Pending {
                owner: owner_dir.to_path_buf(),
                profile: id.to_string(),
                token,
                graph: held.graph,
                safety: held.safety,
                tools: profile.tools().to_vec(),
                policy: profile.policy().clone(),
            });
            Ok(shown)
        }
        Err(err) => {
            audit_hosted_run(owner_dir, &profile, &hosted, Outcome::Deny)?;
            if let Some(hosted_err) = take_hosted_error(&plain) {
                return Err(hosted_error_text(hosted_err));
            }
            Err(err.to_string())
        }
    }
}

fn reject_long_prompt(prompt: &str) -> Result<(), String> {
    if prompt.len() > PROMPT_CAP {
        Err("the prompt is too long".to_string())
    } else {
        Ok(())
    }
}

fn audit_model(
    owner_dir: &Path,
    profile: &Profile,
    kind: LocalKind,
    name: &str,
    outcome: Outcome,
    note: ModelRunNote,
) -> Result<(), String> {
    let row = AuditRow::model_run(profile.owner_id(), profile.id(), kind, name, outcome, note);
    append_audit(owner_dir, row)
}

fn refuse_offline_network(owner_dir: &Path, profile: &Profile, url: &str) -> Result<(), String> {
    let loopback = url_is_loopback(url);
    if allow_model_call(profile.offline_only(), loopback).is_err()
        || allow_profile_run(profile).is_err()
    {
        let row = AuditRow::offline_network(profile.owner_id(), profile.id(), Outcome::Deny);
        append_audit(owner_dir, row)?;
        return Err("this profile stays on this computer".to_string());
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
fn read_test_endpoint(owner_dir: &Path, ports: &[u16]) -> Result<LocalEndpointConfig, String> {
    let text = std::fs::read_to_string(LocalEndpointConfig::path(owner_dir))
        .map_err(|_| "the local model endpoint was not read".to_string())?;
    let rest = text
        .strip_prefix("{\"url\":\"")
        .ok_or_else(|| "the local model endpoint was not read".to_string())?;
    let url = rest
        .strip_suffix("\"}")
        .or_else(|| rest.strip_suffix("\"}\n"))
        .ok_or_else(|| "the local model endpoint was not read".to_string())?;
    if url.contains('"') || url.contains('\\') {
        return Err("the local model endpoint was not read".to_string());
    }
    LocalEndpointConfig::parse(url, ports)
        .map_err(|_| "the local model endpoint was not read".to_string())
}

fn push_json(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            control if control.is_control() => {}
            other => out.push(other),
        }
    }
    out.push('"');
}

fn free_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| "no free port".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "no free port".to_string())?
        .port();
    if !(1024..=65535).contains(&port) {
        return Err("no free port".to_string());
    }
    Ok(port)
}

fn listen_text(err: ListenError) -> String {
    err.to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        choose_share, copy_profile, delete_memory, deny_profile, diff_versions, ensure_notes,
        export_memory, export_saved_profile, import_saved_profile, list_memory, list_notes,
        list_profiles, list_templates, list_versions, memory_mode, pin_saved_module, read_note,
        resume_profile_allowing, rollback_profile, run_profile, run_profile_allowing, save_profile,
        save_profile_choice, save_profile_flag, save_store_error, set_memory_mode, share_status,
        start_from_template, start_share, turn_off_share, Demo, LoopDepthAudit, PageSave, OWNER_ID,
        TOOL_OUTPUT_CAP,
    };
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn the_shell_saves_lists_and_runs_one_local_model() {
        let _guard = pause_lock();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-e2e-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");

        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if let Some(end) = buf.windows(4).position(|mark| mark == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&buf[..end]);
                    let need = headers.lines().find_map(|line| {
                        let rest = line
                            .strip_prefix("Content-Length:")
                            .or_else(|| line.strip_prefix("content-length:"))?;
                        rest.trim().parse::<usize>().ok()
                    });
                    if buf.len() >= end + 4 + need.unwrap_or(0) {
                        break;
                    }
                }
                if buf.len() > 8192 {
                    break;
                }
            }
            let body = r#"{"response":"answer-secret-xyz","eval_count":1.5e1}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });

        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);

        let demo = Demo::start_at(&root).expect("listener");
        assert_eq!(demo.owner_dir(), root.as_path());
        assert!((1024..=65535).contains(&demo.port()));
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"id\":\"home\""));
        assert!(listed.contains("\"name\":\"Home\""));
        assert!(listed.contains("\"kind\":\"ollama\""));
        assert!(listed.contains("\"model\":\"llama3\""));
        let answer =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("run");
        assert_eq!(answer.text, "answer-secret-xyz");
        assert_eq!(answer.loop_status, LoopDepthAudit::RuntimeDefault);
        assert!(run_profile(&root, "home", "prompt-secret-xyz").is_err());

        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        let runs = audit.matches("\"action\":\"model-run\"").count();
        assert_eq!(runs, 1);
        assert!(audit.contains("\"action\":\"profile-save\""));
        assert!(audit.contains("\"prompt_bytes\":"));
        assert!(audit.contains("\"answer_bytes\":"));
        assert!(audit.contains("\"loop_depth\":null"));
        assert!(audit.contains("\"loop_depth_status\":\"runtime-default\""));
        assert!(audit.contains("\"timestamp\":"));
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("answer-secret-xyz"));
        let mode = std::fs::metadata(root.join("audit.jsonl"))
            .expect("audit meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        assert!(demo.health_ok());
        let token = root.join("listen-token");
        let pin = root.join("listen-cert.sha384");
        assert!(token.is_file());
        assert!(pin.is_file());
        demo.shutdown();
        assert!(!token.exists());
        assert!(!pin.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_symlink_owner_dir_is_refused() {
        let root = scratch_dir("meldi-link");
        let real = root.join("real");
        std::fs::create_dir(&real).expect("real");
        let mut perms = std::fs::metadata(&real).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&real, perms).expect("mode");
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        let err = match Demo::start_at(&link) {
            Err(err) => err,
            Ok(_) => panic!("symlink"),
        };
        assert_eq!(err, "the owner directory was not accepted");
        assert!(!real.join("listen-token").exists());
        assert!(!real.join("audit.jsonl").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prompt_over_the_body_cap_is_refused() {
        assert_eq!(super::PROMPT_CAP, 16 * 1024 * 1024);
        let prompt = "x".repeat(super::PROMPT_CAP + 1);
        let err =
            run_profile(std::path::Path::new("missing-owner"), "home", &prompt).expect_err("cap");
        assert_eq!(err, "the prompt is too long");
        assert!(!err.contains('x'));
    }

    #[test]
    fn an_audit_failure_does_not_save_the_profile() {
        let root = scratch_dir("meldi-audit-fail");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        std::os::unix::fs::symlink("missing-audit", root.join("audit.jsonl")).expect("link");
        let err =
            save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect_err("audit");
        assert_eq!(err, "the audit row was not written");
        assert!(
            meldi_core::ProfileStore::open(&root.join("profiles")).is_err()
                || meldi_core::ProfileStore::open(&root.join("profiles"))
                    .expect("store")
                    .latest("home")
                    .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn drop_shuts_the_listener_down() {
        let root = scratch_dir("meldi-drop");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        let demo = Demo::start_at(&root).expect("start");
        let port = demo.port();
        drop(demo);
        assert!(!root.join("listen-token").exists());
        assert!(!root.join("listen-cert.sha384").exists());
        let rebound = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port));
        assert!(rebound.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_early_serve_loop_exit_releases_the_listener() {
        let root = scratch_dir("meldi-early");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        let mut audit = meldi_store::FileAudit::open(&root.join("audit.jsonl")).expect("audit");
        let probe = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).expect("probe");
        let port = probe.local_addr().expect("addr").port();
        drop(probe);
        let listener = meldi_local::LoopbackListener::start(&root, port, "local-owner", &mut audit)
            .expect("listener");
        let port = listener.port();
        let held = std::sync::Arc::new(std::sync::Mutex::new(Some(listener.clone())));
        let bad = root.join("closed-audit");
        std::os::unix::fs::symlink("missing-audit", &bad).expect("link");
        super::serve_loop(listener, bad);
        super::release_listener(&held);
        assert!(!root.join("listen-token").exists());
        assert!(!root.join("listen-cert.sha384").exists());
        let rebound = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port));
        assert!(rebound.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_profile_stores_and_clears_loop_depth() {
        let root = scratch_dir("meldi-depth");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        let depth = meldi_core::LoopDepth::new(4).expect("depth");
        save_profile(&root, "home", "Home", "ollama", "llama3", Some(depth), "").expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"loop_depth\":4"));
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("clear");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"loop_depth\":null"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_page_save_keeps_prompt_persona_and_policy() {
        let root = scratch_dir("meldi-controls");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("first");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let loaded = store.profile_at("home", latest.id()).expect("load");
        let mut policy = std::collections::BTreeMap::new();
        policy.insert("read_note".to_string(), meldi_core::Rule::Ask);
        let kept = loaded
            .with_prompt("Ask first.")
            .with_persona("Careful.")
            .with_policy(policy);
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&kept, None, None).expect("keep");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("page");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let after = store.profile_at("home", latest.id()).expect("after");
        assert_eq!(after.prompt(), "Ask first.");
        assert_eq!(after.persona(), "Careful.");
        assert_eq!(
            after.policy().get("read_note"),
            Some(&meldi_core::Rule::Ask)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_save_after_the_audit_records_a_deny() {
        let root = scratch_dir("meldi-save-fail");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("first");
        let head = root.join("profiles").join("home").join("profile.json");
        let mut bytes = std::fs::read(&head).expect("head");
        bytes.push(b'\n');
        std::fs::write(&head, &bytes).expect("tamper");
        let mut file_perms = std::fs::metadata(&head).expect("file").permissions();
        file_perms.set_mode(0o600);
        std::fs::set_permissions(&head, file_perms).expect("file mode");
        let err =
            save_profile(&root, "home", "Away", "ollama", "llama3", None, "").expect_err("second");
        assert_eq!(err, "an outside edit stops this save");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let version = store.latest("home").expect("latest");
        assert_eq!(version.id(), 1);
        assert!(!root
            .join("profiles")
            .join("home")
            .join("versions")
            .join("2")
            .exists());
        let body = std::str::from_utf8(version.profile_bytes()).expect("utf8");
        assert!(body.contains("Home"));
        assert!(!body.contains("Away"));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(audit.matches("\"action\":\"profile-save\"").count(), 3);
        assert_eq!(audit.matches("\"outcome\":\"allow\"").count(), 2);
        assert_eq!(audit.matches("\"outcome\":\"deny\"").count(), 1);
        let last = audit.lines().next_back().expect("last");
        assert!(last.contains("\"outcome\":\"deny\""));
        assert!(last.contains("\"action\":\"profile-save\""));
        assert!(!audit.contains("prompt"));
        assert!(!audit.contains("Away"));
        assert!(!audit.contains("secret"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_run_records_the_loop_depth_and_hides_the_prompt() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-fail");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf);
            let body = "not-json";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let depth = meldi_core::LoopDepth::new(4).expect("depth");
        let model_ref = meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3")
            .expect("name")
            .with_loop_depth(Some(depth));
        let profile = meldi_core::Profile::new_with_model(
            "home",
            "local-owner",
            "Home",
            Vec::new(),
            Some(model_ref),
        )
        .expect("profile");
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
        let err = run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port])
            .expect_err("depth");
        assert_eq!(
            err,
            "this local runtime does not support per-request loop depth"
        );
        assert!(!err.contains("prompt-secret-xyz"));
        assert!(!err.contains("127.0.0.1"));
        let plain =
            meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("name");
        let plain_profile = meldi_core::Profile::new_with_model(
            "plain",
            "local-owner",
            "Plain",
            Vec::new(),
            Some(plain),
        )
        .expect("profile");
        store.save(&plain_profile, None, None).expect("save");
        let closed = TcpListener::bind("127.0.0.1:0").expect("closed");
        let closed_port = closed.local_addr().expect("addr").port();
        drop(closed);
        let closed_url = format!("http://127.0.0.1:{closed_port}/");
        let _ = std::fs::remove_file(meldi_store::LocalEndpointConfig::path(&root));
        write_endpoint(&root, &closed_url, closed_port);
        let err = run_profile_allowing(&root, "plain", "prompt-secret-xyz", &[closed_port])
            .expect_err("down");
        assert_eq!(err, "the model did not answer");
        write_endpoint(&root, &url, model_port);
        let err = run_profile_allowing(&root, "plain", "prompt-secret-xyz", &[model_port])
            .expect_err("bad");
        assert_eq!(err, "the model answer was not read");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("\"loop_depth\":4"));
        assert!(audit.contains("\"loop_depth_status\":\"unsupported\""));
        assert!(audit.contains("\"loop_depth_status\":\"failed\""));
        assert!(!audit.contains("runtime-default"));
        assert!(audit.contains("\"outcome\":\"deny\""));
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("not-json"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tool_call_pauses_and_an_approval_finishes_the_loop() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-loop");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        let mut dir_perms = std::fs::metadata(&notes).expect("meta").permissions();
        dir_perms.set_mode(0o700);
        std::fs::set_permissions(&notes, dir_perms).expect("notes mode");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let paused =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        assert_eq!(paused.pause_tool.as_deref(), Some("read_note"));
        assert_eq!(paused.pause_input.as_deref(), Some("today.md"));
        assert!(!paused
            .pause_input
            .as_deref()
            .unwrap_or("")
            .contains("prompt-secret-xyz"));
        assert!(!paused
            .pause_input
            .as_deref()
            .unwrap_or("")
            .contains("note-secret-xyz"));
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        assert!(run.pause_tool.is_none());
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("note-secret-xyz"));
        assert!(!audit.contains("today.md"));
        assert!(audit.contains("\"outcome\":\"allow\""));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_default_tools_text_saves() {
        let root = scratch_dir("meldi-default-tools");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(
            &root,
            "home",
            "Home",
            "ollama",
            "llama3",
            None,
            meldi_core::DEFAULT_PROFILE_TOOLS,
        )
        .expect("save");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert_eq!(
            profile.tools(),
            &["read_note".to_string(), "list_notes".to_string()]
        );
        let page = include_str!("../../meldi-ui/src/screen.rs");
        assert!(page.contains("DEFAULT_PROFILE_TOOLS"));
        let fixture = include_str!("../../meldi-ui/src/main.rs");
        assert!(fixture.contains("DEFAULT_PROFILE_TOOLS"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn deny_clears_the_pause_and_a_new_run_drops_an_old_pause() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-deny");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"plain"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let paused =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        assert_eq!(paused.pause_tool.as_deref(), Some("read_note"));
        deny_profile(&root, "home").expect("deny");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("cleared");
        assert_eq!(err, "no tool is waiting");
        let paused = run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port])
            .expect("pause again");
        assert_eq!(paused.pause_tool.as_deref(), Some("read_note"));
        let plain = run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port])
            .expect("new run");
        assert_eq!(plain.text, "plain");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("dropped");
        assert_eq!(err, "no tool is waiting");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("note-secret-xyz"));
        assert!(!audit.contains("today.md"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_setup_error_keeps_the_pause() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-keep");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        let err = resume_profile_allowing(&root, "home", &[]).expect_err("setup");
        assert_eq!(err, "the local model endpoint was not read");
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn notes_skip_links_and_directories_and_stop_at_the_cap() {
        let root = scratch_dir("meldi-notes");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note").expect("note");
        std::fs::create_dir(notes.join("folder")).expect("dir");
        std::os::unix::fs::symlink(notes.join("today.md"), notes.join("link.md")).expect("link");
        for index in 0..40 {
            std::fs::write(notes.join(format!("n{index}.md")), "x").expect("extra");
        }
        let listed = list_notes(&notes).expect("list");
        assert!(!listed.contains("link.md"));
        assert!(!listed.contains("folder"));
        assert!(listed.lines().count() <= meldi_core::LIST_NOTES_CAP);
        let long = "a".repeat(TOOL_OUTPUT_CAP + 8);
        std::fs::write(notes.join("big.md"), long).expect("big");
        assert!(read_note(&notes, "big.md").is_err());
        std::os::unix::fs::symlink(notes.join("today.md"), notes.join("alias.md")).expect("alias");
        assert!(read_note(&notes, "alias.md").is_err());
        let fresh = root.join("fresh-notes");
        ensure_notes(&fresh).expect("create");
        let mode = std::fs::metadata(&fresh)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_note_is_a_tool_error() {
        let root = scratch_dir("meldi-missing");
        let notes = root.join("notes");
        ensure_notes(&notes).expect("notes");
        assert!(read_note(&notes, "absent.md").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn starter_templates_save_and_an_unknown_id_is_refused() {
        let root = scratch_dir("meldi-starters");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        let listed = list_templates();
        assert!(listed.contains("software-development"));
        assert!(listed.contains("research"));
        assert!(listed.contains("cad-simulation"));
        assert!(listed.contains("Software development"));
        start_from_template(&root, "research").expect("start");
        let profiles = list_profiles(&root).expect("list");
        assert!(profiles.contains("\"id\":\"research\""));
        assert!(profiles.contains("Research"));
        let err = start_from_template(&root, "missing").expect_err("unknown");
        assert_eq!(err, "the template was not found");
        assert!(!err.contains("missing"));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("template-start"));
        assert!(!audit.contains("research task"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_second_starter_click_leaves_the_saved_profile() {
        let root = scratch_dir("meldi-starter-again");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        start_from_template(&root, "research").expect("start");
        save_profile(
            &root,
            "research",
            "Research",
            "ollama",
            "llama3",
            None,
            "read_note",
        )
        .expect("save");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let before = store.latest("research").expect("latest");
        let before_id = before.id();
        let profile = store.profile_at("research", before_id).expect("profile");
        let model = profile.model().expect("model").name.clone();
        let tools = profile.tools().to_vec();
        let err = start_from_template(&root, "research").expect_err("again");
        assert_eq!(err, "the starter is already saved");
        assert!(!err.contains("research"));
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let after = store.latest("research").expect("latest");
        assert_eq!(after.id(), before_id);
        let profile = store.profile_at("research", after.id()).expect("profile");
        assert_eq!(profile.model().expect("model").name, model);
        assert_eq!(profile.tools(), tools.as_slice());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_broken_starter_profile_is_not_treated_as_missing() {
        let root = private_dir("meldi-starter-broken");
        start_from_template(&root, "research").expect("start");
        let version = root
            .join("profiles")
            .join("research")
            .join("versions")
            .join("1");
        std::fs::remove_file(version.join("version.json")).expect("meta");
        let before = std::fs::read(root.join("profiles").join("research").join("profile.json"))
            .expect("head");
        let err = start_from_template(&root, "research").expect_err("broken");
        assert_eq!(err, "the profile was not read");
        assert!(!err.contains("research"));
        let after = std::fs::read(root.join("profiles").join("research").join("profile.json"))
            .expect("head");
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_starter_runs_after_the_owner_adds_a_model() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-starter-run");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        start_from_template(&root, "research").expect("start");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let err = run_profile_allowing(&root, "research", "prompt-secret-xyz", &[model_port])
            .expect_err("no model");
        assert_eq!(err, "the profile has no model");
        save_profile(&root, "research", "Research", "ollama", "llama3", None, "").expect("save");
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            let body = r#"{"response":"starter-finished"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let run = run_profile_allowing(&root, "research", "prompt-secret-xyz", &[model_port])
            .expect("run");
        assert_eq!(run.text, "starter-finished");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn an_audit_setup_error_keeps_the_pause() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-audit-keep");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        let audit_path = root.join("audit.jsonl");
        std::fs::remove_file(&audit_path).expect("remove");
        std::os::unix::fs::symlink("missing-audit", &audit_path).expect("link");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("audit");
        assert_eq!(err, "the audit row was not written");
        assert!(!err.contains("today.md"));
        assert!(!err.contains("prompt-secret-xyz"));
        std::fs::remove_file(&audit_path).expect("unlink");
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn pause_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|err| err.into_inner())
    }

    #[cfg(unix)]
    #[test]
    fn demo_start_refuses_a_wide_temp_dir_and_accepts_mode_0700() {
        let wide = scratch_dir("meldi-wide");
        let mut wide_perms = std::fs::metadata(&wide).expect("meta").permissions();
        wide_perms.set_mode(0o755);
        std::fs::set_permissions(&wide, wide_perms).expect("wide mode");
        let err = match Demo::start_at(&wide) {
            Err(err) => err,
            Ok(_) => panic!("wide"),
        };
        assert_eq!(err, "the owner directory was not accepted");
        let private = scratch_dir("meldi-private");
        let mut perms = std::fs::metadata(&private).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&private, perms).expect("mode");
        let demo = Demo::start_at(&private).expect("private");
        drop(demo);
        let _ = std::fs::remove_dir_all(&wide);
        let _ = std::fs::remove_dir_all(&private);
    }

    #[test]
    fn export_then_import_round_trips_and_refuses_an_existing_id() {
        let root = scratch_dir("meldi-export");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let bundle = export_saved_profile(&root, "home").expect("export");
        assert!(bundle.contains("\"profile_id\":\"home\""));
        assert!(!bundle.contains("prompt-secret"));
        let again = scratch_dir("meldi-import");
        let mut perms = std::fs::metadata(&again).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&again, perms).expect("mode");
        import_saved_profile(&again, &bundle).expect("import");
        let listed = list_profiles(&again).expect("list");
        assert!(listed.contains("\"id\":\"home\""));
        let err = import_saved_profile(&again, &bundle).expect_err("exists");
        assert_eq!(err, "the profile is already saved");
        assert!(!err.contains("home"));
        let audit = std::fs::read_to_string(again.join("audit.jsonl")).expect("audit");
        assert_eq!(count_import_rows(&audit, "allow"), 1);
        assert_eq!(count_import_rows(&audit, "deny"), 1);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&again);
    }

    fn count_import_rows(audit: &str, outcome: &str) -> usize {
        audit
            .lines()
            .filter(|line| {
                line.contains("profile-import")
                    && line.contains(&format!("\"outcome\":\"{outcome}\""))
            })
            .count()
    }

    fn private_dir(prefix: &str) -> std::path::PathBuf {
        let root = scratch_dir(prefix);
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn pinned_or_named_bundle(secret: bool) -> String {
        let owner = meldi_core::owner_id_from_bytes(&[3u8; 16]);
        let profile = meldi_core::Profile::new_with_model(
            "notes",
            &owner,
            "Notes",
            vec!["read_note".to_string()],
            Some(
                meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("model"),
            ),
        )
        .expect("profile");
        let pin = meldi_core::pin_module("search", "1", b"bytes").expect("pin");
        let bytes = if secret {
            meldi_core::export_profile(&profile, &[], &["api_token"], &[]).expect("export")
        } else {
            meldi_core::export_profile(&profile, &[pin], &[], &[]).expect("export")
        };
        String::from_utf8(bytes).expect("utf8")
    }

    #[test]
    fn import_saves_a_bundle_with_a_pin() {
        let root = private_dir("meldi-pin");
        let bundle = pinned_or_named_bundle(false);
        import_saved_profile(&root, &bundle).expect("pin import");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let pins = store.pins("notes").expect("pins");
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].id(), "search");
        let exported = export_saved_profile(&root, "notes").expect("export");
        assert!(exported.contains("\"id\":\"search\""));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_import_rows(&audit, "allow"), 1);
        assert_eq!(count_import_rows(&audit, "deny"), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_refuses_a_bundle_with_a_secret_name() {
        let root = private_dir("meldi-secret-name");
        let bundle = pinned_or_named_bundle(true);
        let err = import_saved_profile(&root, &bundle).expect_err("secret");
        assert_eq!(err, "the profile carries secret names");
        assert!(!err.contains("api_token"));
        assert!(!list_profiles(&root).unwrap_or_default().contains("notes"));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_import_rows(&audit, "allow"), 0);
        assert_eq!(count_import_rows(&audit, "deny"), 1);
        assert!(!audit.contains("api_token"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_imported_profile_runs_pauses_and_finishes() {
        let _guard = pause_lock();
        let source = private_dir("meldi-import-src");
        save_profile(
            &source,
            "home",
            "Home",
            "ollama",
            "llama3",
            None,
            "read_note",
        )
        .expect("save");
        let bundle = export_saved_profile(&source, "home").expect("export");
        let root = private_dir("meldi-import-run");
        import_saved_profile(&root, &bundle).expect("import");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        let profile = store.profile_at("home", latest.id()).expect("profile");
        assert_ne!(profile.owner_id(), "local-owner");
        assert_eq!(profile.owner_id().len(), 32);
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let paused =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        assert_eq!(paused.pause_tool.as_deref(), Some("read_note"));
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains(profile.owner_id()));
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("note-secret-xyz"));
        let _ = std::fs::remove_dir_all(&source);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_refuses_each_bad_id_class() {
        let long = "a".repeat(65);
        let bad = [
            "ho\nme",
            "ho\u{0001}me",
            "ho\u{202e}me",
            "ho\u{200b}me",
            long.as_str(),
            "ho\\me",
            "ho:me",
            "ho/me",
            ".home",
        ];
        for id in bad {
            let root = private_dir("meldi-bad-save");
            let err =
                save_profile(&root, id, "Home", "ollama", "llama3", None, "").expect_err("bad");
            assert_eq!(err, "the profile id is not allowed");
            assert!(!err.contains(id));
            assert!(!root.join("profiles").join(id).exists());
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_legacy_id_still_lists_and_loads() {
        let root = private_dir("meldi-legacy");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let from = root.join("profiles").join("home");
        let to = root.join("profiles").join("bad:id");
        std::fs::rename(&from, &to).expect("rename");
        for path in [
            to.join("profile.json"),
            to.join("versions").join("1").join("profile.json"),
        ] {
            let text = std::fs::read_to_string(&path).expect("read");
            std::fs::write(
                &path,
                text.replace("\"profile_id\":\"home\"", "\"profile_id\":\"bad:id\""),
            )
            .expect("write");
        }
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"id\":\"bad:id\""));
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("bad:id").expect("latest");
        let profile = store.profile_at("bad:id", latest.id()).expect("load");
        assert_eq!(profile.id(), "bad:id");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            let body = r#"{"response":"legacy-ok"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let run = run_profile_allowing(&root, "bad:id", "hello", &[model_port]).expect("run");
        assert_eq!(run.text, "legacy-ok");
        let err =
            save_profile(&root, "bad:id", "Home", "ollama", "llama3", None, "").expect_err("edit");
        assert_eq!(err, "the profile id is not allowed");
        assert!(!err.contains("bad:id"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pin_round_trips_through_export() {
        let root = private_dir("meldi-pin-page");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        let bundle = export_saved_profile(&root, "home").expect("export");
        assert!(bundle.contains("\"id\":\"search\""));
        let again = private_dir("meldi-pin-import");
        import_saved_profile(&again, &bundle).expect("import");
        let store = meldi_core::ProfileStore::open(&again.join("profiles")).expect("store");
        let pins = store.pins("home").expect("pins");
        assert_eq!(pins[0].version(), "1");
        let expected = meldi_core::pin_module("search", "1", b"bytes").expect("digest");
        assert_eq!(pins[0].digest(), expected.digest());
        assert!(bundle.contains(expected.digest()));
        std::fs::create_dir(again.join("modules")).expect("modules");
        std::fs::write(again.join("modules").join("search"), b"bytes").expect("module");
        meldi_core::check_pin(&pins, "search", "1", b"bytes").expect("digest check");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&again);
    }

    #[test]
    fn copy_keeps_the_pin_and_refuses_a_used_id() {
        let root = private_dir("meldi-copy");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        copy_profile(&root, "home", "home-copy").expect("copy");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"id\":\"home-copy\""));
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let pins = store.pins("home-copy").expect("pins");
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].id(), "search");
        let copied = store.history("home-copy").expect("copied");
        assert_eq!(copied.len(), 1);
        let same = copy_profile(&root, "home", "home").expect_err("same");
        assert_eq!(same, "the copy uses the same profile id");
        assert!(!same.contains("home"));
        let before_history = store.history("home-copy").expect("before");
        let before_latest = store.latest("home-copy").expect("latest");
        let before_profile = before_latest.profile_bytes().to_vec();
        let before_lock = before_latest.lock_bytes().to_vec();
        let exists = copy_profile(&root, "home", "home-copy").expect_err("exists");
        assert_eq!(exists, "the profile is already saved");
        let after_store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let after_history = after_store.history("home-copy").expect("after");
        assert_eq!(after_history.len(), before_history.len());
        assert_eq!(after_history.len(), 1);
        let after_latest = after_store.latest("home-copy").expect("latest");
        assert_eq!(after_latest.profile_bytes(), before_profile.as_slice());
        assert_eq!(after_latest.lock_bytes(), before_lock.as_slice());
        let bad = copy_profile(&root, "home", "bad:id").expect_err("bad");
        assert_eq!(bad, "the profile id is not allowed");
        assert!(!bad.contains("bad:id"));
        assert!(!list_profiles(&root)
            .expect("list")
            .contains("\"id\":\"bad:id\""));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("\"action\":\"profile-copy\""));
        assert_eq!(count_label_rows(&audit, "profile-copy", "allow"), 3);
        assert_eq!(count_label_rows(&audit, "profile-copy", "deny"), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_copy_writes_one_allow_and_one_deny() {
        let root = private_dir("meldi-copy-audit");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "home-copy", "Copy", "ollama", "llama3", None, "").expect("save");
        let exists = copy_profile(&root, "home", "home-copy").expect_err("exists");
        assert_eq!(exists, "the profile is already saved");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "profile-copy", "allow"), 1);
        assert_eq!(count_label_rows(&audit, "profile-copy", "deny"), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn versions_list_diff_and_rollback_keep_history() {
        let root = private_dir("meldi-versions");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let mut noted = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = noted.latest("home").expect("latest");
        let profile = noted.profile_at("home", latest.id()).expect("profile");
        noted
            .save(&profile, Some("kept"), None)
            .expect("noted save");
        let listed = list_versions(&root, "home").expect("versions");
        assert!(listed.contains("\"version\":1"));
        assert!(listed.contains("\"version\":2"));
        assert!(listed.contains("\"version\":3"));
        assert!(listed.contains("\"timestamp\":"));
        assert!(!listed.contains("\"timestamp\":0"));
        assert!(listed.contains("\"note\":"));
        assert!(listed.contains("\"note\":\"kept\""));
        assert!(!listed.contains("\"note\":\"\""));
        assert!(!listed.contains("schema_version"));
        let diff = diff_versions(&root, "home", "1", "2").expect("diff");
        assert_eq!(diff, "read_note");
        rollback_profile(&root, "home", "1").expect("rollback");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let history = store.history("home").expect("history");
        assert_eq!(history.len(), 4);
        assert_eq!(history[3].profile_bytes(), history[0].profile_bytes());
        assert_eq!(history[1].id(), 2);
        assert_eq!(history[2].note(), Some("kept"));
        let profile_path = root.join("profiles").join("home").join("profile.json");
        let mut bytes = std::fs::read(&profile_path).expect("head");
        bytes.push(b' ');
        std::fs::write(&profile_path, bytes).expect("dirty");
        let err = rollback_profile(&root, "home", "1").expect_err("outside");
        assert_eq!(err, "an outside edit stops this save");
        assert_eq!(store.history("home").expect("history").len(), 4);
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "profile-rollback", "allow"), 2);
        assert_eq!(count_label_rows(&audit, "profile-rollback", "deny"), 1);
        assert!(!audit.contains("read_note"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn write_outside_name(root: &std::path::Path, id: &str, name: &str) {
        let path = root.join("profiles").join(id).join("profile.json");
        let text = std::fs::read_to_string(&path).expect("head");
        let updated = text.replace("\"name\":\"Home\"", &format!("\"name\":\"{name}\""));
        assert_ne!(updated, text);
        std::fs::write(&path, updated).expect("outside");
    }

    #[test]
    fn an_outside_edit_stops_the_page_save_and_offers_the_three_labels() {
        let root = private_dir("meldi-save-conflict");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        write_outside_name(&root, "home", "Disk");
        let err = save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note")
            .expect_err("outside");
        assert_eq!(err, "an outside edit stops this save");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        assert_eq!(store.history("home").expect("history").len(), 1);
        let labels = meldi_core::save_conflict_labels();
        assert_eq!(labels, ["Keep mine", "Keep theirs", "Save as copy"]);
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("Keep mine"));
        assert!(page.contains("Keep theirs"));
        assert!(page.contains("Save as copy"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keep_mine_writes_the_page_profile() {
        let root = private_dir("meldi-keep-mine");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        write_outside_name(&root, "home", "Disk");
        save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "read_note",
                save_choice: "Keep mine",
                copy_id: "",
                offline_only: false,
            },
        )
        .expect("keep mine");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        assert_eq!(
            store
                .profile_at("home", latest.id())
                .expect("profile")
                .tools(),
            &["read_note".to_string()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keep_theirs_writes_the_outside_bytes() {
        let root = private_dir("meldi-keep-theirs");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        write_outside_name(&root, "home", "Disk");
        let outside = std::fs::read(root.join("profiles").join("home").join("profile.json"))
            .expect("outside");
        save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "",
                save_choice: "Keep theirs",
                copy_id: "",
                offline_only: false,
            },
        )
        .expect("keep theirs");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let history = store.history("home").expect("history");
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].profile_bytes(), outside.as_slice());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_as_copy_leaves_the_original_and_refuses_a_used_id() {
        let root = private_dir("meldi-save-copy");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "other", "Home", "ollama", "llama3", None, "").expect("other");
        write_outside_name(&root, "home", "Disk");
        let before =
            std::fs::read(root.join("profiles").join("home").join("profile.json")).expect("head");
        save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "read_note",
                save_choice: "Save as copy",
                copy_id: "home-copy",
                offline_only: false,
            },
        )
        .expect("copy");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        assert_eq!(store.history("home").expect("home").len(), 1);
        assert_eq!(store.history("home-copy").expect("copy").len(), 1);
        assert_eq!(
            std::fs::read(root.join("profiles").join("home").join("profile.json")).expect("head"),
            before
        );
        let same = save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "",
                save_choice: "Save as copy",
                copy_id: "home",
                offline_only: false,
            },
        )
        .expect_err("same");
        assert_eq!(same, "the copy uses the same profile id");
        let target_before =
            std::fs::read(root.join("profiles").join("other").join("profile.json")).expect("other");
        let audit_before = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        let used = save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "",
                save_choice: "Save as copy",
                copy_id: "other",
                offline_only: false,
            },
        )
        .expect_err("used");
        assert_eq!(used, "the profile is already saved");
        assert_eq!(
            std::fs::read(root.join("profiles").join("other").join("profile.json")).expect("other"),
            target_before
        );
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        let added = &audit[audit_before.len()..];
        let allows = added
            .lines()
            .filter(|line| {
                line.contains("\"action\":\"profile-save\"")
                    && line.contains("\"outcome\":\"allow\"")
            })
            .count();
        let denies = added
            .lines()
            .filter(|line| {
                line.contains("\"action\":\"profile-save\"")
                    && line.contains("\"outcome\":\"deny\"")
            })
            .count();
        assert_eq!(allows, 1);
        assert_eq!(denies, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_save_choice_without_an_outside_edit_is_refused() {
        let root = private_dir("meldi-choice-no-edit");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        for choice in ["Keep mine", "Keep theirs", "Save as copy"] {
            let err = save_profile_choice(
                &root,
                PageSave {
                    id: "home",
                    name: "Home",
                    kind: "ollama",
                    model_name: "llama3",
                    loop_depth: None,
                    tools: "read_note",
                    save_choice: choice,
                    copy_id: "home-copy",
                    offline_only: false,
                },
            )
            .expect_err(choice);
            assert_eq!(err, "a save choice needs an outside edit");
        }
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        assert_eq!(store.history("home").expect("history").len(), 1);
        assert!(store.history("home-copy").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_as_copy_keeps_the_pins_of_the_source_profile() {
        let root = private_dir("meldi-copy-pins");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        write_outside_name(&root, "home", "Disk");
        save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "read_note",
                save_choice: "Save as copy",
                copy_id: "home-copy",
                offline_only: false,
            },
        )
        .expect("copy");
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let copied = store.pins("home-copy").expect("copy pins");
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].id(), "search");
        assert_eq!(copied[0].version(), "1");
        let source = store.pins("home").expect("source pins");
        assert_eq!(source.len(), 1);
        assert_eq!(source[0].id(), "search");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keep_theirs_maps_a_foreign_lock() {
        let root = private_dir("meldi-keep-theirs-lock");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        write_outside_name(&root, "home", "Disk");
        std::fs::write(
            root.join("profiles").join("home").join("profile.lock.json"),
            r#"{"kept":true}"#,
        )
        .expect("lock");
        let err = save_profile_choice(
            &root,
            PageSave {
                id: "home",
                name: "Home",
                kind: "ollama",
                model_name: "llama3",
                loop_depth: None,
                tools: "",
                save_choice: "Keep theirs",
                copy_id: "",
                offline_only: false,
            },
        )
        .expect_err("lock");
        assert_eq!(err, "the profile lock is not allowed");
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("The profile lock is not allowed."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keep_mine_maps_a_lock_error() {
        let root = private_dir("meldi-keep-mine-lock");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        write_outside_name(&root, "home", "Disk");
        let pin = meldi_core::pin_module("search", "1", b"bytes").expect("pin");
        let profile = meldi_core::Profile::new_with_model(
            "home",
            OWNER_ID,
            "Home",
            Vec::new(),
            Some(
                meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("model"),
            ),
        )
        .expect("profile");
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let err = match store.save_with_pins(
            &profile,
            &[pin.clone(), pin],
            None,
            Some(meldi_core::SaveChoice::KeepMine),
        ) {
            Err(err) => err,
            Ok(_) => panic!("lock"),
        };
        assert_eq!(err, meldi_core::StoreError::Codec);
        assert_eq!(save_store_error(err), "the profile lock is not allowed");
        let page = include_str!("../../meldi-ui/src/main.rs");
        let after_mine = page
            .split("id=\"keep-mine\"")
            .nth(1)
            .expect("keep mine button");
        assert!(after_mine.contains("id=\"keep-theirs\""));
        let keep_mine = after_mine
            .split("id=\"keep-theirs\"")
            .next()
            .expect("keep mine handler");
        assert!(!keep_mine.contains("id=\"keep-theirs\""));
        assert!(keep_mine.contains("the profile lock is not allowed"));
        assert!(keep_mine.contains("The profile lock is not allowed."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_page_saves_and_reads_a_memory_mode() {
        let root = private_dir("meldi-memory-mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        assert_eq!(memory_mode(&root, "home").expect("missing"), "");
        set_memory_mode(&root, "home", "session").expect("session");
        assert_eq!(memory_mode(&root, "home").expect("session"), "session");
        let unknown = set_memory_mode(&root, "home", "forever").expect_err("unknown");
        assert_eq!(unknown, "the memory mode is not allowed");
        assert_eq!(memory_mode(&root, "home").expect("kept"), "session");
        set_memory_mode(&root, "home", "long-term").expect("long-term");
        assert_eq!(memory_mode(&root, "home").expect("long-term"), "long-term");
        set_memory_mode(&root, "home", "none").expect("none");
        assert_eq!(memory_mode(&root, "home").expect("none"), "none");
        let missing = set_memory_mode(&root, "absent", "session").expect_err("missing");
        assert_eq!(missing, "the profile was not found");
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("None"));
        assert!(page.contains("Session"));
        assert!(page.contains("Long-term"));
        assert!(page.contains("This chooses what the profile remembers."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_legacy_id_can_read_and_save_a_memory_mode() {
        let root = private_dir("meldi-legacy-mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let from = root.join("profiles").join("home");
        let to = root.join("profiles").join("bad:id");
        std::fs::rename(&from, &to).expect("rename");
        for path in [
            to.join("profile.json"),
            to.join("versions").join("1").join("profile.json"),
        ] {
            let text = std::fs::read_to_string(&path).expect("read");
            std::fs::write(
                &path,
                text.replace("\"profile_id\":\"home\"", "\"profile_id\":\"bad:id\""),
            )
            .expect("write");
        }
        set_memory_mode(&root, "bad:id", "session").expect("session");
        assert_eq!(memory_mode(&root, "bad:id").expect("mode"), "session");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_import_and_rollback_keep_the_memory_mode_limit() {
        let root = private_dir("meldi-mode-copy");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        set_memory_mode(&root, "home", "session").expect("session");
        copy_profile(&root, "home", "home-copy").expect("copy");
        assert_eq!(memory_mode(&root, "home-copy").expect("copy mode"), "");
        let bundle = export_saved_profile(&root, "home").expect("export");
        let again = private_dir("meldi-mode-import");
        import_saved_profile(&again, &bundle).expect("import");
        assert_eq!(memory_mode(&again, "home").expect("import mode"), "");
        rollback_profile(&root, "home", "1").expect("rollback");
        assert_eq!(memory_mode(&root, "home").expect("kept"), "session");
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("load_memory_mode"));
        assert!(page.contains("String::from(\"session\")"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&again);
    }

    #[test]
    fn a_memory_mode_write_records_allow_and_deny() {
        let root = private_dir("meldi-mode-audit");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        set_memory_mode(&root, "home", "session").expect("session");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "memory-mode", "allow"), 1);
        assert_eq!(count_label_rows(&audit, "memory-mode", "deny"), 0);
        let db = root.join("memory").join("home").join("memory.sqlite");
        std::fs::remove_file(&db).expect("remove");
        std::fs::create_dir(&db).expect("block");
        let failed = set_memory_mode(&root, "home", "long-term").expect_err("deny");
        assert_eq!(failed, "the memory mode was not saved");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "memory-mode", "allow"), 2);
        assert_eq!(count_label_rows(&audit, "memory-mode", "deny"), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_page_shares_memory_after_confirm() {
        let root = private_dir("meldi-share-page");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "notes", "Notes", "ollama", "llama3", None, "").expect("save");
        assert_eq!(
            share_status(&root, "home").expect("none"),
            "{\"state\":\"none\"}"
        );
        let missing = start_share(&root, "home", "notes", "notes", "no").expect_err("confirm");
        assert_eq!(missing, "sharing needs a confirm");
        assert_eq!(
            share_status(&root, "home").expect("still none"),
            "{\"state\":\"none\"}"
        );
        start_share(&root, "home", "notes", "notes", "yes").expect("share");
        let live = share_status(&root, "home").expect("live");
        assert!(live.contains("\"state\":\"live\""));
        assert!(live.contains("\"receiver\":\"notes\""));
        assert!(live.contains("\"scope\":\"notes\""));
        assert_eq!(
            share_status(&root, "notes").expect("other"),
            "{\"state\":\"none\"}"
        );
        let again = start_share(&root, "home", "notes", "notes", "yes").expect_err("already");
        assert_eq!(again, "sharing is already on");
        turn_off_share(&root, "home").expect("off");
        let pending = share_status(&root, "home").expect("pending");
        assert!(pending.contains("\"state\":\"pending\""));
        choose_share(&root, "home", "Decide later").expect("later");
        let still = share_status(&root, "home").expect("still pending");
        assert!(still.contains("\"state\":\"pending\""));
        choose_share(&root, "home", "Turn sharing back on").expect("back");
        let live_again = share_status(&root, "home").expect("live again");
        assert!(live_again.contains("\"state\":\"live\""));
        turn_off_share(&root, "home").expect("off again");
        choose_share(&root, "home", "Give a copy").expect("keep");
        assert_eq!(
            share_status(&root, "home").expect("ended"),
            "{\"state\":\"none\"}"
        );
        let bad_choice = choose_share(&root, "home", "later").expect_err("choice");
        assert_eq!(bad_choice, "the share choice is not allowed");
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("Share memory"));
        assert!(page.contains("Confirm share"));
        assert!(page.contains("Stop sharing"));
        assert!(
            page.contains("This shares one memory scope with another profile after you confirm.")
        );
        assert!(page.contains("Give a copy"));
        assert!(page.contains("End with no copy"));
        assert!(page.contains("Turn sharing back on"));
        assert!(page.contains("Decide later"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_profile_cannot_share_with_itself() {
        let root = private_dir("meldi-self-share");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let refused = start_share(&root, "home", "home", "notes", "yes").expect_err("self");
        assert_eq!(refused, "a profile cannot share with itself");
        assert_eq!(
            share_status(&root, "home").expect("none"),
            "{\"state\":\"none\"}"
        );
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("A profile cannot share with itself."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn end_with_no_copy_ends_the_share() {
        let root = private_dir("meldi-end-copy");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        save_profile(&root, "notes", "Notes", "ollama", "llama3", None, "").expect("save");
        start_share(&root, "home", "notes", "notes", "yes").expect("share");
        turn_off_share(&root, "home").expect("off");
        choose_share(&root, "home", "End with no copy").expect("end");
        assert_eq!(
            share_status(&root, "home").expect("ended"),
            "{\"state\":\"none\"}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_page_views_exports_and_deletes_stored_notes() {
        let root = private_dir("meldi-memory-notes");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        assert_eq!(list_memory(&root, "home").expect("empty"), "{\"notes\":[]}");
        set_memory_mode(&root, "home", "long-term").expect("long-term");
        {
            let mut store = meldi_store::open(&root).expect("open");
            store.put("home", b"kept-note").expect("put");
        }
        let listed = list_memory(&root, "home").expect("list");
        assert!(listed.contains("kept-note"));
        assert_eq!(export_memory(&root, "home").expect("export"), listed);
        set_memory_mode(&root, "home", "session").expect("session");
        {
            let mut store = meldi_store::open(&root).expect("open session");
            store.put("home", b"session-note").expect("session put");
        }
        let after_session = list_memory(&root, "home").expect("stored only");
        assert!(after_session.contains("kept-note"));
        assert!(!after_session.contains("session-note"));
        delete_memory(&root, "home").expect("delete");
        assert_eq!(list_memory(&root, "home").expect("gone"), "{\"notes\":[]}");
        assert_eq!(memory_mode(&root, "home").expect("mode"), "session");
        set_memory_mode(&root, "home", "long-term").expect("long-term again");
        {
            let mut store = meldi_store::open(&root).expect("open again");
            store.put("home", b"kept-note").expect("put again");
        }
        delete_memory(&root, "home").expect("delete long-term");
        assert_eq!(list_memory(&root, "home").expect("gone"), "{\"notes\":[]}");
        assert_eq!(memory_mode(&root, "home").expect("kept mode"), "long-term");
        let missing = list_memory(&root, "absent").expect_err("missing");
        assert_eq!(missing, "the profile was not found");
        let missing_export = export_memory(&root, "absent").expect_err("missing export");
        assert_eq!(missing_export, "the profile was not found");
        let missing_delete = delete_memory(&root, "absent").expect_err("missing delete");
        assert_eq!(missing_delete, "the profile was not found");
        let page = include_str!("../../meldi-ui/src/main.rs");
        assert!(page.contains("Show notes"));
        assert!(page.contains("Export notes"));
        assert!(page.contains("Delete notes"));
        assert!(page.contains("These notes stay with this profile until you delete them."));
        let bind = include_str!("../../meldi-ui/src/bind.rs");
        assert!(bind.contains("list_memory"));
        assert!(bind.contains("export_memory"));
        assert!(bind.contains("delete_memory"));
        assert!(bind.contains("\"id\""));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_note_that_is_not_utf8_is_refused() {
        let root = private_dir("meldi-notes-utf8");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        set_memory_mode(&root, "home", "long-term").expect("long-term");
        {
            let mut store = meldi_store::open(&root).expect("open");
            store.put("home", &[0xff, 0xfe]).expect("put");
        }
        let listed = list_memory(&root, "home").expect_err("utf8");
        assert_eq!(listed, "the stored notes were not read");
        let exported = export_memory(&root, "home").expect_err("utf8 export");
        assert_eq!(exported, "the stored notes were not exported");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_legacy_id_can_view_export_and_delete_stored_notes() {
        let root = private_dir("meldi-legacy-notes");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let from = root.join("profiles").join("home");
        let to = root.join("profiles").join("bad:id");
        std::fs::rename(&from, &to).expect("rename");
        for path in [
            to.join("profile.json"),
            to.join("versions").join("1").join("profile.json"),
        ] {
            let text = std::fs::read_to_string(&path).expect("read");
            std::fs::write(
                &path,
                text.replace("\"profile_id\":\"home\"", "\"profile_id\":\"bad:id\""),
            )
            .expect("write");
        }
        set_memory_mode(&root, "bad:id", "long-term").expect("long-term");
        {
            let mut store = meldi_store::open(&root).expect("open");
            store.put("bad:id", b"kept-note").expect("put");
        }
        let listed = list_memory(&root, "bad:id").expect("list");
        assert!(listed.contains("kept-note"));
        assert_eq!(export_memory(&root, "bad:id").expect("export"), listed);
        delete_memory(&root, "bad:id").expect("delete");
        assert_eq!(
            list_memory(&root, "bad:id").expect("gone"),
            "{\"notes\":[]}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_memory_notes_command_records_allow_and_deny() {
        let root = private_dir("meldi-notes-audit");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        set_memory_mode(&root, "home", "long-term").expect("long-term");
        {
            let mut store = meldi_store::open(&root).expect("open");
            store.put("home", b"kept-note").expect("put");
        }
        list_memory(&root, "home").expect("list");
        export_memory(&root, "home").expect("export");
        delete_memory(&root, "home").expect("delete");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "memory-view", "allow"), 1);
        assert_eq!(count_label_rows(&audit, "memory-export", "allow"), 1);
        assert_eq!(count_label_rows(&audit, "memory-delete", "allow"), 1);
        assert!(!audit.contains("kept-note"));
        let db = root.join("memory").join("home").join("memory.sqlite");
        std::fs::remove_file(&db).expect("remove");
        std::fs::create_dir(&db).expect("block");
        let failed_list = list_memory(&root, "home").expect_err("deny list");
        assert_eq!(failed_list, "the stored notes were not read");
        let failed_export = export_memory(&root, "home").expect_err("deny export");
        assert_eq!(failed_export, "the stored notes were not exported");
        let failed_delete = delete_memory(&root, "home").expect_err("deny delete");
        assert_eq!(failed_delete, "the stored notes were not deleted");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_label_rows(&audit, "memory-view", "allow"), 2);
        assert_eq!(count_label_rows(&audit, "memory-view", "deny"), 1);
        assert_eq!(count_label_rows(&audit, "memory-export", "allow"), 2);
        assert_eq!(count_label_rows(&audit, "memory-export", "deny"), 1);
        assert_eq!(count_label_rows(&audit, "memory-delete", "allow"), 2);
        assert_eq!(count_label_rows(&audit, "memory-delete", "deny"), 1);
        assert!(!audit.contains("kept-note"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn count_label_rows(audit: &str, label: &str, outcome: &str) -> usize {
        audit
            .lines()
            .filter(|line| {
                line.contains(&format!("\"action\":\"{label}\""))
                    && line.contains(&format!("\"outcome\":\"{outcome}\""))
            })
            .count()
    }

    #[test]
    fn export_accepts_a_page_saved_id() {
        for id in ["Home", "My profile"] {
            let root = private_dir("meldi-page-id");
            save_profile(&root, id, id, "ollama", "llama3", None, "").expect("save");
            let bundle = export_saved_profile(&root, id).expect("export");
            assert!(bundle.contains(&format!("\"profile_id\":\"{id}\"")));
            let again = private_dir("meldi-page-import");
            import_saved_profile(&again, &bundle).expect("import");
            assert!(list_profiles(&again)
                .expect("list")
                .contains(&format!("\"id\":\"{id}\"")));
            let _ = std::fs::remove_dir_all(&root);
            let _ = std::fs::remove_dir_all(&again);
        }
    }

    fn json_escape_id(id: &str) -> String {
        let mut out = String::new();
        for ch in id.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out
    }

    #[test]
    fn import_refuses_an_unsafe_profile_id() {
        let root = private_dir("meldi-bad-id-src");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let bundle = export_saved_profile(&root, "home").expect("export");
        let long = "a".repeat(65);
        let bad = [
            "ho\nme",
            "ho\u{0001}me",
            "ho\u{202e}me",
            "ho\u{200b}me",
            long.as_str(),
            "ho\\me",
            "ho:me",
            "ho/me",
            ".home",
        ];
        for id in bad {
            let dirty = bundle.replace(
                "\"profile_id\":\"home\"",
                &format!("\"profile_id\":\"{}\"", json_escape_id(id)),
            );
            assert_ne!(dirty, bundle);
            let again = private_dir("meldi-bad-id");
            let err = import_saved_profile(&again, &dirty).expect_err("bad");
            assert_eq!(err, "the profile was not imported");
            assert!(!err.contains(id));
            assert!(!again.join("profiles").join(id).exists());
            let listed = list_profiles(&again).unwrap_or_else(|_| "[]".to_string());
            assert!(!listed.contains(id));
            let audit = std::fs::read_to_string(again.join("audit.jsonl")).unwrap_or_default();
            assert!(!audit.contains(id));
            assert_eq!(count_import_rows(&audit, "allow"), 0);
            assert_eq!(count_import_rows(&audit, "deny"), 1);
            let _ = std::fs::remove_dir_all(&again);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_refuses_a_broken_existing_profile() {
        let root = private_dir("meldi-broken");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let bundle = export_saved_profile(&root, "home").expect("export");
        let version = root
            .join("profiles")
            .join("home")
            .join("versions")
            .join("1");
        std::fs::remove_file(version.join("version.json")).expect("meta");
        let before =
            std::fs::read(root.join("profiles").join("home").join("profile.json")).expect("head");
        let err = import_saved_profile(&root, &bundle).expect_err("broken");
        assert_eq!(err, "the profile was not read");
        let after =
            std::fs::read(root.join("profiles").join("home").join("profile.json")).expect("head");
        assert_eq!(before, after);
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_import_rows(&audit, "allow"), 0);
        assert_eq!(count_import_rows(&audit, "deny"), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn import_audits_a_store_open_failure() {
        let root = private_dir("meldi-store-file");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let bundle = export_saved_profile(&root, "home").expect("export");
        let again = private_dir("meldi-store-target");
        std::fs::write(again.join("profiles"), "not-a-dir").expect("file");
        let err = import_saved_profile(&again, &bundle).expect_err("store");
        assert_eq!(err, "the profile store did not open");
        let audit = std::fs::read_to_string(again.join("audit.jsonl")).expect("audit");
        assert_eq!(count_import_rows(&audit, "allow"), 0);
        assert_eq!(count_import_rows(&audit, "deny"), 1);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&again);
    }

    fn count_pin_rows(audit: &str, outcome: &str) -> usize {
        audit
            .lines()
            .filter(|line| {
                line.contains("module-pin") && line.contains(&format!("\"outcome\":\"{outcome}\""))
            })
            .count()
    }

    #[test]
    fn import_audit_failure_saves_nothing() {
        let root = private_dir("meldi-import-audit");
        let source = private_dir("meldi-import-audit-src");
        save_profile(&source, "home", "Home", "ollama", "llama3", None, "").expect("save");
        let bundle = export_saved_profile(&source, "home").expect("export");
        std::os::unix::fs::symlink("missing-audit", root.join("audit.jsonl")).expect("link");
        let err = import_saved_profile(&root, &bundle).expect_err("audit");
        assert_eq!(err, "the audit row was not written");
        assert!(!root.join("profiles").join("home").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&source);
    }

    #[test]
    fn pin_writes_an_audit_row() {
        let root = private_dir("meldi-pin-audit");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_pin_rows(&audit, "allow"), 1);
        assert_eq!(count_pin_rows(&audit, "deny"), 0);
        assert!(!audit.contains("modules"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pin_save_failure_writes_allow_and_deny() {
        let root = private_dir("meldi-pin-save-fail");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        let head = root.join("profiles").join("home").join("profile.json");
        let mut bytes = std::fs::read(&head).expect("head");
        bytes.push(b'\n');
        std::fs::write(&head, &bytes).expect("tamper");
        let err = pin_saved_module(&root, "home", "search", "1").expect_err("save");
        assert_eq!(err, "the module was not pinned");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert_eq!(count_pin_rows(&audit, "allow"), 1);
        assert_eq!(count_pin_rows(&audit, "deny"), 1);
        assert!(!audit.contains("modules"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn pin_refuses_a_symlink_a_fifo_and_an_over_cap_file() {
        let root = private_dir("meldi-pin-file");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::os::unix::fs::symlink("search-real", root.join("modules").join("search"))
            .expect("link");
        let err = pin_saved_module(&root, "home", "search", "1").expect_err("symlink");
        assert_eq!(err, "the module was not pinned");
        std::fs::remove_file(root.join("modules").join("search")).expect("unlink");
        let fifo = root.join("modules").join("search");
        let status = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        assert!(status.success());
        let err = pin_saved_module(&root, "home", "search", "1").expect_err("fifo");
        assert_eq!(err, "the module was not pinned");
        std::fs::remove_file(&fifo).expect("rm fifo");
        std::fs::write(&fifo, vec![0u8; 65_537]).expect("big");
        let err = pin_saved_module(&root, "home", "search", "1").expect_err("cap");
        assert_eq!(err, "the module was not pinned");
        let held = root.join("modules-held");
        std::fs::rename(root.join("modules"), &held).expect("move");
        std::os::unix::fs::symlink(&held, root.join("modules")).expect("dir link");
        let err = pin_saved_module(&root, "home", "search", "1").expect_err("dir");
        assert_eq!(err, "the module was not pinned");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_matching_pin_runs_and_a_changed_pin_stops_before_the_model() {
        let root = private_dir("meldi-pin-run");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            let body = r#"{"response":"pinned-ok"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let run = run_profile_allowing(&root, "home", "hello", &[model_port]).expect("run");
        assert_eq!(run.text, "pinned-ok");
        std::fs::write(root.join("modules").join("search"), b"changed").expect("change");
        let closed = TcpListener::bind("127.0.0.1:0").expect("closed");
        let closed_port = closed.local_addr().expect("addr").port();
        drop(closed);
        write_endpoint(
            &root,
            &format!("http://127.0.0.1:{closed_port}/"),
            closed_port,
        );
        let err =
            run_profile_allowing(&root, "home", "hello", &[closed_port]).expect_err("changed");
        assert_eq!(err, "the module pin does not match");
        std::fs::remove_file(root.join("modules").join("search")).expect("missing");
        let err =
            run_profile_allowing(&root, "home", "hello", &[closed_port]).expect_err("missing");
        assert_eq!(err, "the module pin does not match");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pin_failure_keeps_the_pause() {
        let _guard = pause_lock();
        let root = private_dir("meldi-pin-pause");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        std::fs::create_dir(root.join("modules")).expect("modules");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("module");
        pin_saved_module(&root, "home", "search", "1").expect("pin");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        std::fs::write(root.join("modules").join("search"), b"changed").expect("change");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("pin");
        assert_eq!(err, "the module pin does not match");
        std::fs::write(root.join("modules").join("search"), b"bytes").expect("restore");
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_profile_load_error_keeps_the_pause() {
        let _guard = pause_lock();
        let root = scratch_dir("meldi-load-keep");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            for body in [
                r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#,
                r#"{"response":"finished"}"#,
            ] {
                let Ok((mut sock, _)) = model.accept() else {
                    return;
                };
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        let profiles = root.join("profiles");
        let held = root.join("profiles-held");
        std::fs::rename(&profiles, &held).expect("hide");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("load");
        assert_eq!(err, "the profile was not found");
        assert!(!err.contains("today.md"));
        assert!(!err.contains("prompt-secret-xyz"));
        std::fs::rename(&held, &profiles).expect("restore");
        let run = resume_profile_allowing(&root, "home", &[model_port]).expect("resume");
        assert_eq!(run.text, "finished");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn offline_only_saves_lists_and_keeps_a_loopback_run() {
        let _guard = pause_lock();
        let root = private_dir("meldi-offline");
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
        .expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"offline_only\":true"));
        assert!(listed.contains("\"needs_network\":[]"));
        let store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        assert!(store
            .profile_at("home", latest.id())
            .expect("load")
            .offline_only());

        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|mark| mark == b"\r\n\r\n") {
                    break;
                }
                if buf.len() > 8192 {
                    break;
                }
            }
            let body = r#"{"response":"local-ok","eval_count":1}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let answer =
            run_profile_allowing(&root, "home", "hello", &[model_port]).expect("loopback run");
        assert_eq!(answer.text, "local-ok");

        copy_profile(&root, "home", "away").expect("copy");
        let copied = list_profiles(&root).expect("copied list");
        assert!(copied.contains("\"id\":\"away\""));
        assert!(copied.contains("\"offline_only\":true"));

        let exported = export_saved_profile(&root, "home").expect("export");
        assert!(exported.contains("\"offline_only\":true"));
        let other = private_dir("meldi-offline-import");
        import_saved_profile(&other, &exported).expect("import");
        let imported = list_profiles(&other).expect("imported");
        assert!(imported.contains("\"offline_only\":true"));

        save_profile_flag(
            &root,
            "home",
            "Home",
            "ollama",
            "llama3",
            None,
            "read_note",
            false,
        )
        .expect("second");
        rollback_profile(&root, "home", "1").expect("rollback");
        let rolled = list_profiles(&root).expect("rolled");
        assert!(rolled.contains("\"offline_only\":true"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn offline_only_refuses_a_tool_that_needs_the_network() {
        let root = private_dir("meldi-offline-tool");
        let model =
            meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("name");
        let profile = meldi_core::Profile::new_with_model(
            "home",
            OWNER_ID,
            "Home",
            vec!["fetch_page".to_string()],
            Some(model),
        )
        .expect("profile")
        .with_offline_only(true);
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("fetch_page"));
        write_endpoint(&root, "http://127.0.0.1:11434/", 11434);
        let err = run_profile(&root, "home", "hello").expect_err("deny");
        assert_eq!(err, "this profile stays on this computer");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("offline-network"));
        assert!(audit.contains("\"outcome\":\"deny\""));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_paused_run_cannot_resume_after_offline_only_is_saved() {
        let _guard = pause_lock();
        let root = private_dir("meldi-offline-pause");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            let body = r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        let paused =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        assert_eq!(paused.pause_tool.as_deref(), Some("read_note"));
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
        .expect("offline");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("stale");
        assert_eq!(err, "no tool is waiting");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn offline_only_refuses_a_resume_that_needs_the_network() {
        let _guard = pause_lock();
        let root = private_dir("meldi-offline-resume");
        save_profile(&root, "home", "Home", "ollama", "llama3", None, "read_note").expect("save");
        let notes = root.join("notes");
        std::fs::create_dir(&notes).expect("notes");
        std::fs::write(notes.join("today.md"), "note-secret-xyz").expect("note");
        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            let body = r#"{"response":"{\"name\":\"read_note\",\"path\":\"today.md\"}"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });
        let url = format!("http://127.0.0.1:{model_port}/");
        write_endpoint(&root, &url, model_port);
        run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("pause");
        let model_ref =
            meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("name");
        let switched = meldi_core::Profile::new_with_model(
            "home",
            OWNER_ID,
            "Home",
            vec!["fetch_page".to_string()],
            Some(model_ref),
        )
        .expect("profile")
        .with_offline_only(true);
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&switched, None, None).expect("switch");
        let err = resume_profile_allowing(&root, "home", &[model_port]).expect_err("deny");
        assert_eq!(err, "this profile stays on this computer");
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("offline-network"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_non_loopback_model_url_is_refused() {
        let root = private_dir("meldi-offline-url");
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
        .expect("save");
        let path = meldi_store::LocalEndpointConfig::path(&root);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("config");
        let mut perms = std::fs::metadata(path.parent().expect("parent"))
            .expect("meta")
            .permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(path.parent().expect("parent"), perms).expect("dir");
        std::fs::write(&path, "{\"url\":\"http://example.com:11434/\"}").expect("file");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&path, perms).expect("mode");
        let err = run_profile(&root, "home", "hello").expect_err("deny");
        assert_eq!(err, "the local model endpoint was not read");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_profile_that_cannot_be_read_does_not_list_as_online() {
        let root = private_dir("meldi-offline-list");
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
        .expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"offline_only\":true"));
        let profile_path = root
            .join("profiles")
            .join("home")
            .join("versions")
            .join("1")
            .join("profile.json");
        std::fs::write(&profile_path, "{").expect("break");
        let err = list_profiles(&root).expect_err("unread");
        assert_eq!(err, "the profile list failed");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn scratch_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("{prefix}-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        root
    }

    fn write_endpoint(root: &std::path::Path, url: &str, port: u16) {
        let checked = meldi_store::LocalEndpointConfig::parse(url, &[port]).expect("url");
        let path = meldi_store::LocalEndpointConfig::path(root);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("config");
        let mut perms = std::fs::metadata(path.parent().expect("parent"))
            .expect("meta")
            .permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(path.parent().expect("parent"), perms).expect("dir");
        std::fs::write(&path, format!("{{\"url\":\"{}\"}}", checked.url())).expect("file");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&path, perms).expect("mode");
    }

    #[test]
    fn a_hosted_run_refuses_a_missing_key_and_holds_the_key_name_only() {
        let _guard = pause_lock();
        let root = private_dir("meldi-hosted-run");
        let profile =
            meldi_core::Profile::new("home", OWNER_ID, "Home", vec!["read_note".to_string()])
                .expect("profile");
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
        crate::hosted_cmd::save_hosted_picker(&root, "home", "openai", "gpt-test", "openai/home")
            .expect("hosted");
        let err = run_profile(&root, "home", "Say the note.").expect_err("missing key");
        assert_eq!(err, "the key name is not in the store");
        assert!(!err.contains("hidden-bytes-xyz"));
        assert!(!err.contains("api_key"));
        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        assert!(audit.contains("hosted-run"));
        assert!(audit.contains("openai/home"));
        assert!(!audit.contains("hidden-bytes-xyz"));
        let view = crate::hosted_cmd::read_hosted_picker(&root, "home").expect("read");
        assert_eq!(view.key_name, "openai/home");
        let json = crate::hosted_cmd::hosted_view_json(&view);
        assert!(json.contains("openai/home"));
        assert!(!json.contains("hidden-bytes-xyz"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_offline_only_profile_refuses_a_hosted_save() {
        let root = private_dir("meldi-hosted-off");
        let profile =
            meldi_core::Profile::new("home", OWNER_ID, "Home", vec!["read_note".to_string()])
                .expect("profile")
                .with_offline_only(true);
        let mut store = meldi_core::ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
        assert_eq!(
            crate::hosted_cmd::save_hosted_picker(
                &root,
                "home",
                "openai",
                "gpt-test",
                "openai/home"
            ),
            Err("this profile stays on this computer".to_string())
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
