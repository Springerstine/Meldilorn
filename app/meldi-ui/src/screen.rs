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
    pub profiles: Vec<ProfileSummary>,
    pub editor_label: &'static str,
    pub editor_help: &'static str,
    pub controls: &'static [Control],
    pub values: ProfileEditor,
    pub shows_graph: bool,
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
            help: "This keeps the profile on this computer.",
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
        shows_graph: false,
    }
}

pub fn simple_markup(screen: &SimpleScreen) -> String {
    let mut list = String::new();
    for row in &screen.profiles {
        list.push_str("<li>");
        list.push_str(&escape(&row.name));
        list.push_str("</li>");
    }
    let fields = [
        ("name", &screen.controls[0], screen.values.name.as_str()),
        (
            "model",
            &screen.controls[1],
            screen.values.model_name.as_str(),
        ),
        ("tools", &screen.controls[2], screen.values.tools.as_str()),
        (
            "memory",
            &screen.controls[3],
            screen.values.memory_mode.as_str(),
        ),
    ];
    let mut editor = String::new();
    for (id, control, value) in fields {
        editor.push_str(&field(id, control, value));
    }
    let checked = if screen.values.offline_only {
        " checked"
    } else {
        ""
    };
    let stay = &screen.controls[4];
    editor.push_str(&format!(
        "<label for=\"stay\">{label}</label><input id=\"stay\" type=\"checkbox\"{checked}><p>{help}</p>",
        label = escape(stay.label),
        help = escape(stay.help),
    ));
    let graph = if screen.shows_graph {
        "<canvas id=\"graph\"></canvas>"
    } else {
        ""
    };
    format!(
        "{graph}<section id=\"profile-list\"><h1>{}</h1><p>{}</p><ul>{}</ul></section><section id=\"profile-editor\"><h1>{}</h1><p>{}</p>{}</section>",
        escape(screen.list_label),
        escape(screen.list_help),
        list,
        escape(screen.editor_label),
        escape(screen.editor_help),
        editor
    )
}

fn field(id: &str, control: &Control, value: &str) -> String {
    format!(
        "<label for=\"{id}\">{}</label><input id=\"{id}\" type=\"text\" value=\"{}\"><p>{}</p>",
        escape(control.label),
        escape(value),
        escape(control.help)
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{simple_markup, simple_screen, Control};
    use meldi_core::{ProfileEditor, ProfileSummary, UiPort};

    struct Fixture;

    impl UiPort for Fixture {
        fn profiles(&self) -> Vec<ProfileSummary> {
            vec![
                ProfileSummary {
                    id: "home".to_string(),
                    name: "Home".to_string(),
                },
                ProfileSummary {
                    id: "notes".to_string(),
                    name: "Notes".to_string(),
                },
            ]
        }

        fn editor(&self) -> Option<ProfileEditor> {
            Some(ProfileEditor {
                id: "home".to_string(),
                name: "Home".to_string(),
                model_name: "local".to_string(),
                tools: "read".to_string(),
                memory_mode: "session".to_string(),
                offline_only: true,
            })
        }
    }

    #[test]
    fn simple_mode_shows_the_list_and_the_editor_without_a_graph() {
        let screen = simple_screen(&Fixture);
        assert_eq!(screen.profiles.len(), 2);
        assert!(!screen.shows_graph);
        let markup = simple_markup(&screen);
        assert!(markup.contains("id=\"profile-list\""));
        assert!(markup.contains("id=\"profile-editor\""));
        assert!(markup.contains("Home"));
        assert!(markup.contains("Notes"));
        assert!(markup.contains("value=\"local\""));
        assert!(markup.contains("checked"));
        assert!(!markup.contains("canvas"));
        assert!(!markup.to_ascii_lowercase().contains("graph"));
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
