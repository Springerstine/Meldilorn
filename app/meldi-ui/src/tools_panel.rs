// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tool catalog and policy panel for simple mode.
//! Reads come from `UiPort`. Saves stay shell commands.
//! The later merge mounts this panel on the page.

use meldi_core::{PolicyRow, Rule, ToolCatalogRow, UiPort};

/// Permission text for a tool that stays on this computer.
pub const STAYS_ON_THIS_COMPUTER: &str = "This tool stays on this computer.";

/// One catalog row on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogControl {
    pub name: String,
    pub enabled: bool,
    pub stays_on_this_computer: bool,
    pub permission_text: String,
    pub enable_label: &'static str,
    pub enable_help: &'static str,
}

/// One policy row on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyControl {
    pub tool: String,
    pub stored_rule: Option<Rule>,
    pub stored_text: String,
    pub rule_label: &'static str,
    pub rule_help: &'static str,
}

/// The tool catalog and the policy editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsPanel {
    pub catalog_label: &'static str,
    pub catalog_help: &'static str,
    pub policy_label: &'static str,
    pub policy_help: &'static str,
    pub catalog: Vec<CatalogControl>,
    pub policy: Vec<PolicyControl>,
}

/// Build the panel from the frozen `UiPort` read methods.
/// Saves stay shell commands.
#[allow(dead_code)]
pub fn tools_panel(port: &impl UiPort) -> ToolsPanel {
    ToolsPanel {
        catalog_label: "Tools",
        catalog_help: "Add or remove a tool. The row shows the permission before you enable it.",
        policy_label: "Policy",
        policy_help: "Set allow, ask, or deny for each tool. A missing rule never becomes allow.",
        catalog: port
            .tool_catalog()
            .into_iter()
            .map(catalog_control)
            .collect(),
        policy: port
            .policy_rules()
            .into_iter()
            .map(policy_control)
            .collect(),
    }
}

/// The tools text that a later save sends to the shell.
#[allow(dead_code)]
pub fn tools_text(rows: &[CatalogControl]) -> String {
    rows.iter()
        .filter(|row| row.enabled)
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Accept only `allow`, `ask`, or `deny`.
/// A missing rule never becomes Allow.
#[allow(dead_code)]
pub fn parse_rule_choice(text: &str) -> Result<Rule, &'static str> {
    Rule::parse(text).ok_or("the policy rule is not allowed")
}

/// Effective rule for the page.
/// A stored rule wins. Else a declared tool is Ask. Any other tool is Deny.
#[allow(dead_code)]
pub fn shown_rule(stored: Option<Rule>, declared: bool) -> Rule {
    if let Some(rule) = stored {
        return rule;
    }
    if declared {
        Rule::Ask
    } else {
        Rule::Deny
    }
}

fn catalog_control(row: ToolCatalogRow) -> CatalogControl {
    CatalogControl {
        name: row.name,
        enabled: row.enabled,
        stays_on_this_computer: row.stays_on_this_computer,
        permission_text: if row.permission_text.is_empty() {
            STAYS_ON_THIS_COMPUTER.to_string()
        } else {
            row.permission_text
        },
        enable_label: "Enable",
        enable_help: "This adds the tool to the profile. Read the permission first.",
    }
}

fn policy_control(row: PolicyRow) -> PolicyControl {
    let stored_text = match row.rule {
        Some(rule) => rule.as_str().to_string(),
        None => String::new(),
    };
    PolicyControl {
        tool: row.tool,
        stored_rule: row.rule,
        stored_text,
        rule_label: "Rule",
        rule_help: "Choose allow, ask, or deny. An empty stored rule is not allow.",
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_rule_choice, shown_rule, tools_panel, tools_text, STAYS_ON_THIS_COMPUTER};
    use meldi_core::{
        ModelPickerView, PersonaView, PolicyRow, ProfileEditor, ProfileSummary, Rule,
        ToolCatalogRow, UiPort,
    };

    struct Fixture {
        catalog: Vec<ToolCatalogRow>,
        policy: Vec<PolicyRow>,
    }

    impl UiPort for Fixture {
        fn profiles(&self) -> Vec<ProfileSummary> {
            Vec::new()
        }

        fn editor(&self) -> Option<ProfileEditor> {
            None
        }

        fn tool_catalog(&self) -> Vec<ToolCatalogRow> {
            self.catalog.clone()
        }

        fn policy_rules(&self) -> Vec<PolicyRow> {
            self.policy.clone()
        }

        fn persona_view(&self) -> PersonaView {
            PersonaView {
                prompt: String::new(),
                persona: String::new(),
            }
        }

        fn model_picker(&self) -> ModelPickerView {
            ModelPickerView {
                kind: String::new(),
                name: String::new(),
                loop_depth: None,
                endpoint_url: String::new(),
            }
        }
    }

    fn built_in(name: &str, enabled: bool) -> ToolCatalogRow {
        ToolCatalogRow {
            name: name.to_string(),
            enabled,
            stays_on_this_computer: true,
            permission_text: STAYS_ON_THIS_COMPUTER.to_string(),
        }
    }

    #[test]
    fn the_panel_lists_the_two_built_in_tools() {
        let port = Fixture {
            catalog: vec![built_in("read_note", true), built_in("list_notes", false)],
            policy: vec![
                PolicyRow {
                    tool: "read_note".to_string(),
                    rule: None,
                },
                PolicyRow {
                    tool: "list_notes".to_string(),
                    rule: None,
                },
            ],
        };
        let panel = tools_panel(&port);
        assert_eq!(panel.catalog.len(), 2);
        assert_eq!(panel.catalog[0].name, "read_note");
        assert_eq!(panel.catalog[1].name, "list_notes");
        assert_eq!(panel.catalog[0].permission_text, STAYS_ON_THIS_COMPUTER);
        assert_eq!(panel.catalog[1].permission_text, STAYS_ON_THIS_COMPUTER);
        assert!(panel.catalog[0].enabled);
        assert!(!panel.catalog[1].enabled);
        assert_eq!(tools_text(&panel.catalog), "read_note");
        assert_eq!(panel.policy[0].stored_rule, None);
        assert_eq!(shown_rule(None, true), Rule::Ask);
        assert_eq!(shown_rule(None, false), Rule::Deny);
        assert_ne!(shown_rule(None, true), Rule::Allow);
        assert_ne!(shown_rule(None, false), Rule::Allow);
    }

    #[test]
    fn a_stored_rule_wins_and_a_bad_rule_is_refused() {
        assert_eq!(shown_rule(Some(Rule::Allow), false), Rule::Allow);
        assert_eq!(shown_rule(Some(Rule::Deny), true), Rule::Deny);
        assert_eq!(parse_rule_choice("ask").expect("ask"), Rule::Ask);
        assert_eq!(
            parse_rule_choice("yes").expect_err("bad"),
            "the policy rule is not allowed"
        );
        assert_eq!(
            parse_rule_choice("").expect_err("empty"),
            "the policy rule is not allowed"
        );
    }
}
