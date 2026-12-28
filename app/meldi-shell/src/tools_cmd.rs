// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tool catalog and policy commands.
//! Reads return JSON. Saves write the profile store.
//! This module does not open a socket. It does not store a secret.

use std::collections::BTreeMap;
use std::path::Path;

use meldi_core::{
    catalog_rows_for, saved_profile_id_ok, AuditPort, AuditRow, PolicyRow, Profile, ProfileStore,
    Rule, StoreError, ToolCatalogRow,
};
use meldi_store::FileAudit;

const CATALOG_TOOLS: [&str; 2] = ["read_note", "list_notes"];

/// Catalog JSON for one saved profile.
/// Each built-in row says that the tool stays on this computer.
pub fn list_tool_catalog(owner_dir: &Path, id: &str) -> Result<String, String> {
    let profile = load_profile(owner_dir, id)?;
    Ok(encode_catalog(&catalog_rows_for(&profile)))
}

/// Policy JSON for one saved profile.
/// `rule` is null when the owner has not stored a rule.
pub fn list_policy_rules(owner_dir: &Path, id: &str) -> Result<String, String> {
    let profile = load_profile(owner_dir, id)?;
    Ok(encode_policy(&policy_rows_for(&profile), &profile))
}

/// Add or remove one catalog tool. Keep the saved controls.
/// A missing rule never becomes Allow.
pub fn save_tool_enabled(
    owner_dir: &Path,
    id: &str,
    name: &str,
    enabled: bool,
) -> Result<(), String> {
    if !CATALOG_TOOLS.contains(&name) {
        return Err("the tool name is not allowed".to_string());
    }
    let profile = load_profile(owner_dir, id)?;
    let mut tools = profile.tools().to_vec();
    if enabled {
        if !tools.iter().any(|tool| tool == name) {
            tools.push(name.to_string());
        }
    } else {
        tools.retain(|tool| tool != name);
    }
    let next = rebuild(&profile, tools, profile.policy().clone())?;
    save_profile(owner_dir, &next)
}

/// Store one policy rule. The text must be `allow`, `ask`, or `deny`.
/// A missing rule never becomes Allow.
pub fn save_policy_rule(
    owner_dir: &Path,
    id: &str,
    tool: &str,
    rule_text: &str,
) -> Result<(), String> {
    let profile = load_profile(owner_dir, id)?;
    let known = CATALOG_TOOLS.contains(&tool)
        || profile.tools().iter().any(|name| name == tool)
        || profile.policy().contains_key(tool);
    if tool.is_empty() || !known {
        return Err("the tool name is not allowed".to_string());
    }
    let rule = Rule::parse(rule_text).ok_or("the policy rule is not allowed")?;
    let mut policy = profile.policy().clone();
    policy.insert(tool.to_string(), rule);
    let next = rebuild(&profile, profile.tools().to_vec(), policy)?;
    save_profile(owner_dir, &next)
}

fn load_profile(owner_dir: &Path, id: &str) -> Result<Profile, String> {
    if !saved_profile_id_ok(id) {
        return Err("the profile id is not allowed".to_string());
    }
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())?;
    let latest = store
        .latest(id)
        .map_err(|_| "the profile was not found".to_string())?;
    store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not found".to_string())
}

fn rebuild(
    profile: &Profile,
    tools: Vec<String>,
    policy: BTreeMap<String, Rule>,
) -> Result<Profile, String> {
    Profile::new_with_model(
        profile.id(),
        profile.owner_id(),
        profile.name(),
        tools,
        profile.model().cloned(),
    )
    .map(|next| {
        next.with_offline_only(profile.offline_only())
            .with_prompt(profile.prompt())
            .with_persona(profile.persona())
            .with_policy(policy)
    })
    .map_err(|_| "the profile was not accepted".to_string())
}

fn save_profile(owner_dir: &Path, profile: &Profile) -> Result<(), String> {
    let saved = profile.model().ok_or("the profile has no model")?;
    let row = AuditRow::profile_save(profile.owner_id(), profile.id(), saved.kind, &saved.name);
    append_audit(owner_dir, row)?;
    let store_result = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open".to_string())
        .and_then(|mut store| {
            store
                .save(profile, None, None)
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
    clear_held(owner_dir, profile.id());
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

fn save_store_error(err: StoreError) -> String {
    match err {
        StoreError::OutsideEdit => "an outside edit stops this save".to_string(),
        _ => "the profile was not saved".to_string(),
    }
}

fn append_audit(owner_dir: &Path, row: AuditRow) -> Result<(), String> {
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit row was not written".to_string())?;
    audit
        .append(row)
        .map_err(|_| "the audit row was not written".to_string())
}

fn policy_rows_for(profile: &Profile) -> Vec<PolicyRow> {
    let mut names: Vec<String> = CATALOG_TOOLS
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    for tool in profile.tools() {
        if !names.iter().any(|name| name == tool) {
            names.push(tool.clone());
        }
    }
    for tool in profile.policy().keys() {
        if !names.iter().any(|name| name == tool) {
            names.push(tool.clone());
        }
    }
    names
        .into_iter()
        .map(|tool| PolicyRow {
            rule: profile.policy().get(&tool).copied(),
            tool,
        })
        .collect()
}

fn encode_catalog(rows: &[ToolCatalogRow]) -> String {
    let mut out = String::from("[");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"name\":");
        push_json(&mut out, &row.name);
        out.push_str(",\"enabled\":");
        out.push_str(if row.enabled { "true" } else { "false" });
        out.push_str(",\"stays_on_this_computer\":");
        out.push_str(if row.stays_on_this_computer {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"permission_text\":");
        push_json(&mut out, &row.permission_text);
        out.push('}');
    }
    out.push(']');
    out
}

fn encode_policy(rows: &[PolicyRow], profile: &Profile) -> String {
    let mut out = String::from("[");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"tool\":");
        push_json(&mut out, &row.tool);
        out.push_str(",\"rule\":");
        match row.rule {
            Some(rule) => push_json(&mut out, rule.as_str()),
            None => out.push_str("null"),
        }
        out.push_str(",\"effective\":");
        push_json(&mut out, profile.loop_rule(&row.tool).as_str());
        out.push('}');
    }
    out.push(']');
    out
}

fn push_json(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::{list_policy_rules, list_tool_catalog, save_policy_rule, save_tool_enabled};

    const STAYS_ON_THIS_COMPUTER: &str = "This tool stays on this computer.";
    use meldi_core::{tool_is_local, ModelRef, Profile, ProfileStore, Rule};
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;

    fn scratch_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("{prefix}-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    fn write_profile(root: &std::path::Path, tools: &[&str], policy: BTreeMap<String, Rule>) {
        let model = ModelRef::new(meldi_core::LocalKind::Ollama, "llama3").expect("model");
        let profile = Profile::new_with_model(
            "home",
            "local-owner",
            "Home",
            tools.iter().map(|tool| (*tool).to_string()).collect(),
            Some(model),
        )
        .expect("profile")
        .with_prompt("Ask first.")
        .with_persona("Careful.")
        .with_offline_only(true)
        .with_policy(policy);
        let mut store = ProfileStore::open(&root.join("profiles")).expect("store");
        store.save(&profile, None, None).expect("save");
    }

    fn load(root: &std::path::Path) -> Profile {
        let store = ProfileStore::open(&root.join("profiles")).expect("store");
        let latest = store.latest("home").expect("latest");
        store.profile_at("home", latest.id()).expect("load")
    }

    #[test]
    fn catalog_json_names_the_two_built_in_tools() {
        let root = scratch_dir("meldi-tools-catalog");
        write_profile(&root, &["read_note", "list_notes"], BTreeMap::new());
        let json = list_tool_catalog(&root, "home").expect("catalog");
        assert!(json.contains("\"name\":\"read_note\""));
        assert!(json.contains("\"name\":\"list_notes\""));
        assert!(json.contains(STAYS_ON_THIS_COMPUTER));
        assert!(json.contains("\"stays_on_this_computer\":true"));
        assert!(!json.contains("fetch_page"));
        assert!(tool_is_local("read_note"));
        assert!(!tool_is_local("fetch_page"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_rule_stays_ask_or_deny() {
        let root = scratch_dir("meldi-tools-ask");
        write_profile(&root, &["read_note"], BTreeMap::new());
        let json = list_policy_rules(&root, "home").expect("policy");
        assert!(json.contains("\"tool\":\"read_note\",\"rule\":null,\"effective\":\"ask\""));
        assert!(json.contains("\"tool\":\"list_notes\",\"rule\":null,\"effective\":\"deny\""));
        assert!(!json.contains("\"effective\":\"allow\""));
        let loaded = load(&root);
        assert_eq!(loaded.loop_rule("read_note"), Rule::Ask);
        assert_eq!(loaded.loop_rule("fetch_page"), Rule::Deny);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_tool_and_rule_keep_the_saved_controls() {
        let root = scratch_dir("meldi-tools-save");
        write_profile(&root, &["read_note"], BTreeMap::new());
        save_tool_enabled(&root, "home", "list_notes", true).expect("enable");
        save_policy_rule(&root, "home", "read_note", "deny").expect("rule");
        let loaded = load(&root);
        assert_eq!(
            loaded.tools(),
            &["read_note".to_string(), "list_notes".to_string()]
        );
        assert_eq!(loaded.policy().get("read_note"), Some(&Rule::Deny));
        assert_eq!(loaded.loop_rule("read_note"), Rule::Deny);
        assert_eq!(loaded.loop_rule("list_notes"), Rule::Ask);
        assert_ne!(loaded.loop_rule("list_notes"), Rule::Allow);
        assert_eq!(loaded.prompt(), "Ask first.");
        assert_eq!(loaded.persona(), "Careful.");
        assert!(loaded.offline_only());
        let err = save_policy_rule(&root, "home", "read_note", "yes").expect_err("bad");
        assert_eq!(err, "the policy rule is not allowed");
        let err = save_tool_enabled(&root, "home", "fetch_page", true).expect_err("tool");
        assert_eq!(err, "the tool name is not allowed");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_disabled_tool_never_reports_effective_allow() {
        let root = scratch_dir("meldi-tools-deny");
        let mut policy = BTreeMap::new();
        policy.insert("list_notes".to_string(), Rule::Allow);
        write_profile(&root, &["read_note"], policy);
        let json = list_policy_rules(&root, "home").expect("policy");
        assert!(json.contains("\"tool\":\"list_notes\""));
        assert!(json.contains("\"effective\":\"deny\""));
        assert!(!json.contains("\"effective\":\"allow\""));
        let loaded = load(&root);
        assert_eq!(loaded.loop_rule("list_notes"), Rule::Deny);
        assert_eq!(loaded.policy().get("list_notes"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
