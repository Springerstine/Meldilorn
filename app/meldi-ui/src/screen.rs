// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Simple mode. A profile list and a profile editor. No graph.

use meldi_core::{ProfileEditor, ProfileSummary, UiPort};

pub struct Control {
    pub label: &'static str,
    pub help: &'static str,
}

pub struct SimpleScreen {
    pub list_label: &'static str,
    pub list_help: &'static str,
    #[allow(dead_code)]
    pub profiles: Vec<ProfileSummary>,
    pub editor_label: &'static str,
    pub editor_help: &'static str,
    pub controls: &'static [Control],
    pub values: ProfileEditor,
}

pub fn editor_controls() -> &'static [Control] {
    &[
        Control {
            label: "Name",
            help: "This is the name shown in the list.",
        },
        Control {
            label: "Model",
            help: "This is the model the profile calls.",
        },
        Control {
            label: "Tools",
            help: "These are the tools the profile may use.",
        },
        Control {
            label: "Memory",
            help: "This chooses what the profile remembers.",
        },
        Control {
            label: "Stay on this computer",
            help: "This blocks network access by the modules in this profile.",
        },
    ]
}

pub fn simple_screen(port: &impl UiPort) -> SimpleScreen {
    let values = port.editor().unwrap_or(ProfileEditor {
        id: String::new(),
        name: String::new(),
        model_name: String::new(),
        tools: String::new(),
        memory_mode: String::new(),
        offline_only: false,
    });
    SimpleScreen {
        list_label: "Profiles",
        list_help: "These are the profiles on this computer.",
        profiles: port.profiles(),
        editor_label: "Profile",
        editor_help: "Change the settings for the open profile.",
        controls: editor_controls(),
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::{simple_screen, Control};
    use meldi_core::{ProfileEditor, ProfileSummary, UiPort};

    fn fixture_profile() -> meldi_core::Profile {
        let model =
            meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "local").expect("model");
        meldi_core::Profile::new_with_model(
            "home",
            "local-owner",
            "Home",
            vec!["read_note".to_string(), "list_notes".to_string()],
            Some(model),
        )
        .expect("fixture profile")
        .with_offline_only(true)
    }

    struct Fixture;

    impl UiPort for Fixture {
        fn profiles(&self) -> Vec<ProfileSummary> {
            vec![
                ProfileSummary {
                    id: "home".to_string(),
                    name: "Home".to_string(),
                    model: None,
                    version: 0,
                    offline_only: false,
                    needs_network: Vec::new(),
                },
                ProfileSummary {
                    id: "notes".to_string(),
                    name: "Notes".to_string(),
                    model: None,
                    version: 0,
                    offline_only: false,
                    needs_network: Vec::new(),
                },
            ]
        }

        fn editor(&self) -> Option<ProfileEditor> {
            Some(ProfileEditor {
                id: "home".to_string(),
                name: "Home".to_string(),
                model_name: "local".to_string(),
                tools: meldi_core::DEFAULT_PROFILE_TOOLS.to_string(),
                memory_mode: "session".to_string(),
                offline_only: true,
            })
        }

        fn tool_catalog(&self) -> Vec<meldi_core::ToolCatalogRow> {
            meldi_core::catalog_rows_for(&fixture_profile())
        }

        fn policy_rules(&self) -> Vec<meldi_core::PolicyRow> {
            meldi_core::policy_rows_for(&fixture_profile())
        }

        fn persona_view(&self) -> meldi_core::PersonaView {
            meldi_core::persona_view_for(&fixture_profile())
        }

        fn model_picker(&self) -> meldi_core::ModelPickerView {
            meldi_core::model_picker_view(&fixture_profile(), meldi_core::DEFAULT_OLLAMA_URL)
        }
    }

    #[test]
    fn simple_mode_shows_the_list_and_the_editor_without_a_graph() {
        let screen = simple_screen(&Fixture);
        assert_eq!(screen.profiles.len(), 2);
        assert_eq!(screen.profiles[0].name, "Home");
        assert_eq!(screen.profiles[1].name, "Notes");
        assert_eq!(screen.values.model_name, "local");
        assert!(screen.values.offline_only);
        assert_eq!(screen.controls.len(), 5);
        let page = include_str!("main.rs");
        assert!(page.contains("id=\"profile-list\""));
        assert!(page.contains("id=\"starters\""));
        assert!(page.contains("id=\"profile-editor\""));
        assert!(!page.contains("inner_html"));
        assert!(!page.contains("canvas"));
    }

    #[test]
    fn each_control_has_one_sentence_of_help() {
        let screen = simple_screen(&Fixture);
        let mut texts = vec![
            (screen.list_label, screen.list_help),
            (screen.editor_label, screen.editor_help),
        ];
        for control in screen.controls {
            texts.push((control.label, control.help));
            assert_one_sentence(control);
        }
        for (label, help) in texts {
            assert!(!label.is_empty());
            assert_one_sentence_text(help);
            assert!(!banned(label), "{label}");
            assert!(!banned(help), "{help}");
        }
    }

    fn assert_one_sentence(control: &Control) {
        assert_one_sentence_text(control.help);
    }

    fn assert_one_sentence_text(help: &str) {
        assert!(help.ends_with('.'), "{help}");
        assert_eq!(help.matches('.').count(), 1, "{help}");
    }

    fn banned(text: &str) -> bool {
        let lower = format!(" {text} ").to_ascii_lowercase();
        [" git ", " lockfile ", " wasm ", " port "]
            .iter()
            .any(|word| lower.contains(word))
    }
}
