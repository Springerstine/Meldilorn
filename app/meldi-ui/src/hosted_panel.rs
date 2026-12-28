// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hosted model panel. The page stores the key name only.
//! The later merge mounts this module. This panel asks for no API key.
//! Bedrock stays out.

use meldi_core::hosted_profile::{parse_hosted_model, HostedKind, HostedModelRef};

/// Permission text for a hosted row. The page stores the key name only.
pub const HOSTED_KEY_NAME_ONLY: &str = "The page stores the key name only.";

/// Hosted kinds the panel may show. Bedrock is absent.
pub const HOSTED_KINDS: [&str; 2] = ["openai", "anthropic"];

/// One labelled control on the hosted panel.
pub struct Control {
    pub label: &'static str,
    pub help: &'static str,
}

/// Values the hosted panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedPanelValues {
    pub kind: String,
    pub name: String,
    pub key_name: String,
}

/// The hosted panel the simple page can show.
pub struct HostedPanel {
    pub label: &'static str,
    pub help: &'static str,
    pub controls: &'static [Control],
    pub kinds: &'static [&'static str],
    pub values: HostedPanelValues,
}

pub fn hosted_kinds() -> &'static [&'static str] {
    &HOSTED_KINDS
}

pub fn hosted_controls() -> &'static [Control] {
    &[
        Control {
            label: "Hosted kind",
            help: "This chooses OpenAI or Anthropic. Bedrock stays later.",
        },
        Control {
            label: "Hosted model name",
            help: "This is the hosted model the profile names.",
        },
        Control {
            label: "Key name",
            help: HOSTED_KEY_NAME_ONLY,
        },
    ]
}

/// Empty values. The page asks for no API key.
pub fn empty_hosted_panel() -> HostedPanel {
    HostedPanel {
        label: "Hosted model",
        help: "Pick a hosted model. Store the key name only.",
        controls: hosted_controls(),
        kinds: hosted_kinds(),
        values: HostedPanelValues {
            kind: String::new(),
            name: String::new(),
            key_name: String::new(),
        },
    }
}

/// Build the panel from saved kind, name, and key name.
pub fn hosted_panel_from(kind: &str, name: &str, key_name: &str) -> HostedPanel {
    let mut panel = empty_hosted_panel();
    panel.values = HostedPanelValues {
        kind: kind.to_string(),
        name: name.to_string(),
        key_name: key_name.to_string(),
    };
    panel
}

/// A hosted kind is accepted. Bedrock and a local kind are refused.
pub fn parse_hosted_kind(text: &str) -> Result<HostedKind, &'static str> {
    HostedKind::parse(text).ok_or("the hosted kind is not known")
}

/// Parse the three hosted fields. The key value is never accepted.
pub fn parse_hosted_fields(
    kind: &str,
    name: &str,
    key_name: &str,
) -> Result<HostedModelRef, &'static str> {
    parse_hosted_model(kind, name, key_name).ok_or("the hosted model is not allowed")
}

/// WHILE offline only, the panel is not ready for a hosted call.
pub fn hosted_panel_ready(offline_only: bool, kind: &str, name: &str, key_name: &str) -> bool {
    if offline_only {
        return false;
    }
    parse_hosted_fields(kind, name, key_name).is_ok()
}

/// Clear the hosted picker fields.
pub fn clear_hosted_fields() -> HostedPanelValues {
    HostedPanelValues {
        kind: String::new(),
        name: String::new(),
        key_name: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        clear_hosted_fields, empty_hosted_panel, hosted_kinds, hosted_panel_from,
        hosted_panel_ready, parse_hosted_fields, parse_hosted_kind, HOSTED_KEY_NAME_ONLY,
    };

    #[test]
    fn the_panel_names_the_key_name_rule() {
        assert!(HOSTED_KEY_NAME_ONLY.contains("key name only"));
        let panel = empty_hosted_panel();
        assert_eq!(panel.kinds, hosted_kinds());
        assert!(!panel.kinds.contains(&"bedrock"));
        assert!(!panel.kinds.contains(&"ollama"));
        assert_eq!(panel.controls.len(), 3);
        assert!(panel.controls[2].help.contains("key name only"));
        assert!(panel.values.key_name.is_empty());
    }

    #[test]
    fn hosted_fields_accept_openai_and_refuse_bedrock() {
        assert!(parse_hosted_kind("openai").is_ok());
        assert!(parse_hosted_kind("anthropic").is_ok());
        assert!(parse_hosted_kind("bedrock").is_err());
        assert!(parse_hosted_kind("ollama").is_err());
        let model = parse_hosted_fields("openai", "gpt-test", "openai/home").expect("model");
        assert_eq!(model.key_name.as_str(), "openai/home");
        assert!(parse_hosted_fields("openai", "gpt-test", "anthropic/home").is_err());
        let shown = hosted_panel_from("openai", "gpt-test", "openai/home");
        assert_eq!(shown.values.key_name, "openai/home");
        let cleared = clear_hosted_fields();
        assert!(cleared.kind.is_empty());
        assert!(cleared.name.is_empty());
        assert!(cleared.key_name.is_empty());
    }

    #[test]
    fn offline_only_is_not_ready_for_a_hosted_call() {
        assert!(hosted_panel_ready(
            false,
            "openai",
            "gpt-test",
            "openai/home"
        ));
        assert!(!hosted_panel_ready(
            true,
            "openai",
            "gpt-test",
            "openai/home"
        ));
        assert!(!hosted_panel_ready(
            false,
            "bedrock",
            "gpt-test",
            "openai/home"
        ));
    }
}
