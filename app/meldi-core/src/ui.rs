// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The page reaches the core only through this trait.
//! This module does not open a socket. It does not sign.

use crate::model::ModelRef;
use crate::offline::tool_is_local;
use crate::profile::Profile;
use crate::safety::Rule;

/// One row in the profile list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub model: Option<ModelRef>,
    pub version: u64,
    pub offline_only: bool,
    pub needs_network: Vec<String>,
}

/// The settings the profile editor shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEditor {
    pub id: String,
    pub name: String,
    pub model_name: String,
    pub tools: String,
    pub memory_mode: String,
    pub offline_only: bool,
}

/// One built-in tool on the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCatalogRow {
    pub name: String,
    pub enabled: bool,
    pub stays_on_this_computer: bool,
    pub permission_text: String,
}

/// One policy row. `rule` is absent when the owner has not stored a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyRow {
    pub tool: String,
    pub rule: Option<Rule>,
}

/// Prompt and persona text for the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonaView {
    pub prompt: String,
    pub persona: String,
}

/// Local model and loopback endpoint for the picker.
/// Hosted rows stay out until ADR-0023 is ACCEPTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPickerView {
    pub kind: String,
    pub name: String,
    pub loop_depth: Option<u8>,
    pub endpoint_url: String,
}

/// The two built-in tools. Each stays on this computer.
pub fn catalog_rows_for(profile: &Profile) -> Vec<ToolCatalogRow> {
    ["read_note", "list_notes"]
        .into_iter()
        .map(|name| ToolCatalogRow {
            name: name.to_string(),
            enabled: profile.tools().iter().any(|tool| tool == name),
            stays_on_this_computer: tool_is_local(name),
            permission_text: "This tool stays on this computer.".to_string(),
        })
        .collect()
}

/// The page calls this trait.
/// Saves stay shell commands. `PageProfiles` in the page crate is a fixture.
pub trait UiPort {
    fn profiles(&self) -> Vec<ProfileSummary>;
    fn editor(&self) -> Option<ProfileEditor>;
    fn tool_catalog(&self) -> Vec<ToolCatalogRow>;
    fn policy_rules(&self) -> Vec<PolicyRow>;
    fn persona_view(&self) -> PersonaView;
    fn model_picker(&self) -> ModelPickerView;
}

#[cfg(test)]
mod tests {
    use super::catalog_rows_for;
    use crate::profile::Profile;

    #[test]
    fn catalog_rows_name_the_two_built_in_tools() {
        let profile = Profile::new(
            "p",
            "owner",
            "work",
            vec!["read_note".to_string(), "list_notes".to_string()],
        )
        .expect("profile");
        let rows = catalog_rows_for(&profile);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "read_note");
        assert_eq!(rows[1].name, "list_notes");
        assert!(rows[0].enabled);
        assert!(rows[1].enabled);
        assert!(rows[0].stays_on_this_computer);
        assert!(rows[1].stays_on_this_computer);
        assert_eq!(rows[0].permission_text, "This tool stays on this computer.");
        assert_eq!(rows[1].permission_text, "This tool stays on this computer.");
        assert!(!crate::offline::tool_is_local("fetch_page"));
    }
}
