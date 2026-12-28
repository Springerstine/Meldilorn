// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tool catalog and policy rows for simple mode.
//! The later merge re-exports this module and calls it from the `UiPort` adapters.
//! This module does not open a socket. It does not store a secret.

use std::collections::BTreeMap;

use crate::offline::tool_is_local;
use crate::profile::{Profile, StoreError};
use crate::safety::Rule;
use crate::ui::{catalog_rows_for, PolicyRow, ToolCatalogRow};

/// The two built-in tools on the catalog.
pub const CATALOG_TOOLS: [&str; 2] = ["read_note", "list_notes"];

/// Permission text for a tool that stays on this computer.
pub const STAYS_ON_THIS_COMPUTER: &str = "This tool stays on this computer.";

/// Permission text for any other tool name.
pub const NEEDS_NETWORK: &str = "This tool needs the network.";

/// Why a catalog or policy change was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogError {
    /// The tool name is not a catalog tool.
    Tool,
    /// The rule text is not `allow`, `ask`, or `deny`.
    Rule,
    /// The profile fields were not accepted.
    Profile,
}

/// Catalog rows for `read_note` and `list_notes`.
/// Each row says that the tool stays on this computer.
#[allow(dead_code)]
pub fn catalog_rows(profile: &Profile) -> Vec<ToolCatalogRow> {
    catalog_rows_for(profile)
}

/// Permission text for one tool name.
/// A catalog tool stays on this computer. Any other name needs the network.
#[allow(dead_code)]
pub fn permission_text(name: &str) -> &'static str {
    if tool_is_local(name) {
        STAYS_ON_THIS_COMPUTER
    } else {
        NEEDS_NETWORK
    }
}

/// True when the name is one of the two catalog tools.
#[allow(dead_code)]
pub fn is_catalog_tool(name: &str) -> bool {
    CATALOG_TOOLS.contains(&name)
}

/// Policy rows for the catalog tools, the declared tools, and any stored rule.
/// `rule` is absent when the owner has not stored a rule.
#[allow(dead_code)]
pub fn policy_rows_for(profile: &Profile) -> Vec<PolicyRow> {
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

/// The loop rule for one tool.
/// A stored rule wins. Else a declared tool is Ask. Any other tool is Deny.
/// A missing rule never becomes Allow.
#[allow(dead_code)]
pub fn effective_rule(profile: &Profile, tool: &str) -> Rule {
    profile.loop_rule(tool)
}

/// Return the profile with one catalog tool added or removed.
/// The prompt, persona, policy, model, and offline-only flag stay.
/// A missing rule never becomes Allow.
#[allow(dead_code)]
pub fn with_tool_enabled(
    profile: &Profile,
    name: &str,
    enabled: bool,
) -> Result<Profile, CatalogError> {
    if !is_catalog_tool(name) {
        return Err(CatalogError::Tool);
    }
    let mut tools = profile.tools().to_vec();
    if enabled {
        if !tools.iter().any(|tool| tool == name) {
            tools.push(name.to_string());
        }
    } else {
        tools.retain(|tool| tool != name);
    }
    rebuild(profile, tools, profile.policy().clone())
}

/// Return the profile with one stored rule.
/// The text must be `allow`, `ask`, or `deny`.
/// A missing rule never becomes Allow.
#[allow(dead_code)]
pub fn with_stored_rule(
    profile: &Profile,
    tool: &str,
    rule_text: &str,
) -> Result<Profile, CatalogError> {
    if tool.is_empty() {
        return Err(CatalogError::Tool);
    }
    let known = is_catalog_tool(tool)
        || profile.tools().iter().any(|name| name == tool)
        || profile.policy().contains_key(tool);
    if !known {
        return Err(CatalogError::Tool);
    }
    let rule = Rule::parse(rule_text).ok_or(CatalogError::Rule)?;
    let mut policy = profile.policy().clone();
    policy.insert(tool.to_string(), rule);
    rebuild(profile, profile.tools().to_vec(), policy)
}

fn rebuild(
    profile: &Profile,
    tools: Vec<String>,
    policy: BTreeMap<String, Rule>,
) -> Result<Profile, CatalogError> {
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
    .map_err(|_: StoreError| CatalogError::Profile)
}

#[cfg(test)]
mod tests {
    use super::{
        catalog_rows, effective_rule, permission_text, policy_rows_for, with_stored_rule,
        with_tool_enabled, CatalogError, NEEDS_NETWORK, STAYS_ON_THIS_COMPUTER,
    };
    use crate::profile::Profile;
    use crate::safety::Rule;

    fn sample(tools: &[&str]) -> Profile {
        Profile::new(
            "p",
            "owner",
            "work",
            tools.iter().map(|tool| (*tool).to_string()).collect(),
        )
        .expect("profile")
        .with_prompt("Ask first.")
        .with_persona("Careful.")
        .with_offline_only(true)
    }

    #[test]
    fn catalog_lists_the_two_built_in_tools() {
        let profile = sample(&["read_note", "list_notes"]);
        let rows = catalog_rows(&profile);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "read_note");
        assert_eq!(rows[1].name, "list_notes");
        assert!(rows[0].enabled);
        assert!(rows[1].enabled);
        assert!(rows[0].stays_on_this_computer);
        assert!(rows[1].stays_on_this_computer);
        assert_eq!(rows[0].permission_text, STAYS_ON_THIS_COMPUTER);
        assert_eq!(rows[1].permission_text, STAYS_ON_THIS_COMPUTER);
        assert_eq!(permission_text("read_note"), STAYS_ON_THIS_COMPUTER);
        assert_eq!(permission_text("list_notes"), STAYS_ON_THIS_COMPUTER);
        assert_eq!(permission_text("fetch_page"), NEEDS_NETWORK);
        assert!(!crate::offline::tool_is_local("fetch_page"));
    }

    #[test]
    fn a_disabled_row_still_shows_the_permission_text() {
        let profile = sample(&[]);
        let rows = catalog_rows(&profile);
        assert!(!rows[0].enabled);
        assert!(!rows[1].enabled);
        assert_eq!(rows[0].permission_text, STAYS_ON_THIS_COMPUTER);
        assert_eq!(rows[1].permission_text, STAYS_ON_THIS_COMPUTER);
    }

    #[test]
    fn a_declared_tool_without_a_stored_rule_stays_ask() {
        let profile = sample(&["read_note"]);
        assert_eq!(effective_rule(&profile, "read_note"), Rule::Ask);
        assert_eq!(effective_rule(&profile, "list_notes"), Rule::Deny);
        assert_eq!(effective_rule(&profile, "fetch_page"), Rule::Deny);
        assert_ne!(effective_rule(&profile, "read_note"), Rule::Allow);
        assert_ne!(effective_rule(&profile, "fetch_page"), Rule::Allow);
        let rows = policy_rows_for(&profile);
        assert_eq!(rows[0].tool, "read_note");
        assert_eq!(rows[0].rule, None);
        assert_eq!(rows[1].tool, "list_notes");
        assert_eq!(rows[1].rule, None);
    }

    #[test]
    fn a_stored_rule_wins() {
        let mut policy = std::collections::BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Allow);
        policy.insert("list_notes".to_string(), Rule::Deny);
        let profile = sample(&["read_note", "list_notes"]).with_policy(policy);
        assert_eq!(effective_rule(&profile, "read_note"), Rule::Allow);
        assert_eq!(effective_rule(&profile, "list_notes"), Rule::Deny);
        let rows = policy_rows_for(&profile);
        assert_eq!(rows[0].rule, Some(Rule::Allow));
        assert_eq!(rows[1].rule, Some(Rule::Deny));
    }

    #[test]
    fn enable_and_disable_keep_the_saved_controls() {
        let mut policy = std::collections::BTreeMap::new();
        policy.insert("read_note".to_string(), Rule::Ask);
        let profile = sample(&["read_note"]).with_policy(policy);
        let enabled = with_tool_enabled(&profile, "list_notes", true).expect("enable");
        assert_eq!(
            enabled.tools(),
            &["read_note".to_string(), "list_notes".to_string()]
        );
        assert_eq!(enabled.prompt(), "Ask first.");
        assert_eq!(enabled.persona(), "Careful.");
        assert!(enabled.offline_only());
        assert_eq!(enabled.policy().get("read_note"), Some(&Rule::Ask));
        assert_eq!(effective_rule(&enabled, "list_notes"), Rule::Ask);
        assert_ne!(effective_rule(&enabled, "list_notes"), Rule::Allow);
        let disabled = with_tool_enabled(&enabled, "read_note", false).expect("disable");
        assert_eq!(disabled.tools(), &["list_notes".to_string()]);
        assert_eq!(disabled.policy().get("read_note"), Some(&Rule::Ask));
        assert_eq!(effective_rule(&disabled, "read_note"), Rule::Ask);
    }

    #[test]
    fn a_bad_rule_or_a_foreign_tool_is_refused() {
        let profile = sample(&["read_note"]);
        assert_eq!(
            with_stored_rule(&profile, "read_note", "yes").err(),
            Some(CatalogError::Rule)
        );
        assert_eq!(
            with_tool_enabled(&profile, "fetch_page", true).err(),
            Some(CatalogError::Tool)
        );
        assert_eq!(
            with_stored_rule(&profile, "fetch_page", "allow").err(),
            Some(CatalogError::Tool)
        );
        let stored = with_stored_rule(&profile, "read_note", "deny").expect("rule");
        assert_eq!(stored.policy().get("read_note"), Some(&Rule::Deny));
        assert_eq!(effective_rule(&stored, "read_note"), Rule::Deny);
        assert_eq!(stored.prompt(), "Ask first.");
        assert!(stored.offline_only());
    }
}
