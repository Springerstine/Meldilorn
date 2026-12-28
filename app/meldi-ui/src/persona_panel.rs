// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Prompt and persona panel.
//! The page reads `UiPort`. Save stays a shell command.
//! This module does not open a file, a socket, or a secret.
//! The later merge draws this screen from `main.rs` and binds `save_persona`.

use meldi_core::{PersonaView, UiPort};

/// Shell command that saves the prompt and persona.
#[allow(dead_code)]
pub const SAVE_COMMAND: &str = "save_persona";

/// One labeled control and its one-sentence help.
#[allow(dead_code)]
pub struct Control {
    pub label: &'static str,
    pub help: &'static str,
}

/// The prompt and persona screen.
#[allow(dead_code)]
pub struct PersonaScreen {
    pub label: &'static str,
    pub help: &'static str,
    pub prompt: Control,
    pub persona: Control,
    pub save_label: &'static str,
    pub save_help: &'static str,
    pub values: PersonaView,
    pub save_command: &'static str,
}

/// Build the screen from the frozen `UiPort` read.
#[allow(dead_code)]
pub fn persona_screen(port: &impl UiPort) -> PersonaScreen {
    PersonaScreen {
        label: "Prompt and persona",
        help: "Edit the prompt and the persona for this profile.",
        prompt: Control {
            label: "Prompt",
            help: "This is the saved prompt for the profile.",
        },
        persona: Control {
            label: "Persona",
            help: "This is the saved persona for the profile.",
        },
        save_label: "Save a version",
        save_help: "This writes a new profile version.",
        values: port.persona_view(),
        save_command: SAVE_COMMAND,
    }
}

#[cfg(test)]
mod tests {
    use super::{persona_screen, SAVE_COMMAND};
    use meldi_core::{
        ModelPickerView, PersonaView, PolicyRow, ProfileEditor, ProfileSummary, ToolCatalogRow,
        UiPort,
    };

    struct Fixture {
        prompt: &'static str,
        persona: &'static str,
    }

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
                prompt: self.prompt.to_string(),
                persona: self.persona.to_string(),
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

    #[test]
    fn the_panel_reads_persona_view_and_names_the_save_command() {
        let screen = persona_screen(&Fixture {
            prompt: "Ask first.",
            persona: "Careful.",
        });
        assert_eq!(screen.values.prompt, "Ask first.");
        assert_eq!(screen.values.persona, "Careful.");
        assert_eq!(screen.save_command, "save_persona");
        assert_eq!(SAVE_COMMAND, "save_persona");
        assert_eq!(screen.prompt.label, "Prompt");
        assert_eq!(screen.persona.label, "Persona");
    }

    #[test]
    fn missing_text_shows_as_empty() {
        let screen = persona_screen(&Fixture {
            prompt: "",
            persona: "",
        });
        assert_eq!(screen.values.prompt, "");
        assert_eq!(screen.values.persona, "");
    }

    #[test]
    fn each_control_has_one_sentence_of_help() {
        let screen = persona_screen(&Fixture {
            prompt: "",
            persona: "",
        });
        let texts = [
            (screen.label, screen.help),
            (screen.prompt.label, screen.prompt.help),
            (screen.persona.label, screen.persona.help),
            (screen.save_label, screen.save_help),
        ];
        for (label, help) in texts {
            assert!(!label.is_empty());
            assert!(help.ends_with('.'), "{help}");
            assert_eq!(help.matches('.').count(), 1, "{help}");
            assert!(!banned(label), "{label}");
            assert!(!banned(help), "{help}");
        }
    }

    fn banned(text: &str) -> bool {
        let lower = format!(" {text} ").to_ascii_lowercase();
        [" git ", " lockfile ", " wasm ", " port "]
            .iter()
            .any(|word| lower.contains(word))
    }
}
