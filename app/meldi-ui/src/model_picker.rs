// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local model picker panel. The page reads `UiPort`. Saves stay shell commands.
//! Hosted rows stay out until ADR-0023 is ACCEPTED. This panel asks for no secret.
//! The later merge mounts this panel from `main.rs`.

#![allow(dead_code)]

use meldi_core::{LocalKind, LoopDepth, ModelPickerView, UiPort};

/// One labelled control on the picker.
pub struct Control {
    pub label: &'static str,
    pub help: &'static str,
}

/// The local picker the simple page can show.
pub struct PickerPanel {
    pub label: &'static str,
    pub help: &'static str,
    pub controls: &'static [Control],
    pub kinds: &'static [&'static str],
    pub values: ModelPickerView,
}

/// Local kinds only. Hosted names stay off this list.
pub fn local_kinds() -> &'static [&'static str] {
    &["ollama", "llama_cpp"]
}

pub fn picker_controls() -> &'static [Control] {
    &[
        Control {
            label: "Model kind",
            help: "This chooses Ollama or llama.cpp on this computer.",
        },
        Control {
            label: "Model name",
            help: "This is the local model the profile calls.",
        },
        Control {
            label: "Loop depth",
            help: "Leave this empty for the runtime default, or enter a whole number from 1 to 8.",
        },
        Control {
            label: "Local address",
            help: "This is the loopback address of the local model server.",
        },
    ]
}

/// Read the frozen `UiPort` picker method. The page does not open the endpoint file.
pub fn picker_panel(port: &impl UiPort) -> PickerPanel {
    PickerPanel {
        label: "Model",
        help: "Pick a local model for this profile.",
        controls: picker_controls(),
        kinds: local_kinds(),
        values: port.model_picker(),
    }
}

/// Empty text is the runtime default. A whole number from 1 to 8 is a depth.
pub fn parse_loop_field(text: &str) -> Result<Option<LoopDepth>, &'static str> {
    LoopDepth::parse_field(text)
}

/// A local kind is accepted. Any other kind is refused.
pub fn parse_local_kind(text: &str) -> Result<LocalKind, &'static str> {
    LocalKind::parse(text).ok_or("the model kind is not known")
}

/// Show the saved depth as text. Empty text is the runtime default.
pub fn depth_text(depth: Option<u8>) -> String {
    match depth {
        Some(value) => value.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{depth_text, parse_local_kind, parse_loop_field, picker_panel};
    use meldi_core::{
        ModelPickerView, PersonaView, PolicyRow, ProfileEditor, ProfileSummary, ToolCatalogRow,
        UiPort,
    };

    struct Fixture;

    impl UiPort for Fixture {
        fn profiles(&self) -> Vec<ProfileSummary> {
            Vec::new()
        }

        fn editor(&self) -> Option<ProfileEditor> {
            None
        }

        fn tool_catalog(&self) -> Vec<ToolCatalogRow> {
            Vec::new()
        }

        fn policy_rules(&self) -> Vec<PolicyRow> {
            Vec::new()
        }

        fn persona_view(&self) -> PersonaView {
            PersonaView {
                prompt: String::new(),
                persona: String::new(),
            }
        }

        fn model_picker(&self) -> ModelPickerView {
            ModelPickerView {
                kind: "ollama".to_string(),
                name: "llama3".to_string(),
                loop_depth: Some(4),
                endpoint_url: "http://127.0.0.1:11434/".to_string(),
            }
        }
    }

    #[test]
    fn the_panel_reads_the_frozen_picker_fields() {
        let panel = picker_panel(&Fixture);
        assert_eq!(panel.values.kind, "ollama");
        assert_eq!(panel.values.name, "llama3");
        assert_eq!(panel.values.loop_depth, Some(4));
        assert_eq!(panel.values.endpoint_url, "http://127.0.0.1:11434/");
        assert_eq!(panel.kinds, ["ollama", "llama_cpp"]);
        assert_eq!(panel.controls.len(), 4);
        assert_eq!(depth_text(panel.values.loop_depth), "4");
        assert_eq!(depth_text(None), "");
    }

    #[test]
    fn the_panel_lists_local_kinds_and_asks_for_no_key() {
        let source = include_str!("model_picker.rs");
        let code = source.split("#[cfg(test)]").next().expect("code");
        assert!(code.contains("UiPort"));
        assert!(!code.contains("openai"));
        assert!(!code.contains("anthropic"));
        assert!(!code.contains("api_key"));
        assert!(!code.contains("API key"));
        assert!(!code.contains("meldi-store"));
        assert!(!code.contains("LocalClient"));
        assert!(parse_local_kind("ollama").is_ok());
        assert!(parse_local_kind("llama_cpp").is_ok());
        assert!(parse_local_kind("openai").is_err());
        assert_eq!(parse_loop_field("").expect("empty"), None);
        assert!(parse_loop_field("9").is_err());
    }
}
