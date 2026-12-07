// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::OnceLock;

use dioxus::prelude::*;
use spike_s2b_fixtures::{
    apply_diff_command, diff_command_from_key, diff_keys_help, diff_model, diff_status,
    diff_summary, DiffCam, DiffModel,
};

use crate::measure::scroll_into;

fn model() -> &'static DiffModel {
    static MODEL: OnceLock<DiffModel> = OnceLock::new();
    MODEL.get_or_init(diff_model)
}

fn key_name(event: &Event<KeyboardData>) -> String {
    match event.key() {
        Key::ArrowLeft => "ArrowLeft".to_string(),
        Key::ArrowRight => "ArrowRight".to_string(),
        Key::ArrowUp => "ArrowUp".to_string(),
        Key::ArrowDown => "ArrowDown".to_string(),
        Key::Home => "Home".to_string(),
        Key::End => "End".to_string(),
        Key::PageUp => "PageUp".to_string(),
        Key::PageDown => "PageDown".to_string(),
        Key::Character(text) => text,
        _ => String::new(),
    }
}

#[component]
pub fn DiffScreen() -> Element {
    let mut current = use_signal(|| 0u32);
    let summary = diff_summary();
    let help = diff_keys_help();
    let left_name = model().left_name;
    let right_name = model().right_name;
    let status = diff_status(&model().rows[current() as usize], model().rows.len() as u32);
    let active = format!("diff-row-{}", current());
    let rows = model().rows.clone();

    rsx! {
        section { id: "diff-screen",
            p { id: "diff-summary", "{summary}" }
            p { id: "diff-help", "{help}" }
            div {
                id: "diff-view",
                role: "grid",
                tabindex: "0",
                aria_label: "Side by side text diff",
                aria_describedby: "diff-help",
                aria_activedescendant: "{active}",
                onkeydown: move |event| {
                    let Some(cmd) = diff_command_from_key(&key_name(&event)) else {
                        return;
                    };
                    event.prevent_default();
                    let mut cam = DiffCam { row: current() };
                    apply_diff_command(&mut cam, cmd, model().rows.len() as u32);
                    current.set(cam.row);
                    scroll_into(&format!("diff-row-{}", cam.row));
                },
                div { role: "row", class: "diff-head",
                    div { role: "columnheader", "Mark" }
                    div { role: "columnheader", "{left_name}" }
                    div { role: "columnheader", "{right_name}" }
                }
                div { id: "diff-scroll",
                    for row in rows {
                        div {
                            key: "{row.index}",
                            id: "diff-row-{row.index}",
                            role: "row",
                            aria_label: if row.changed { format!("Row {} changed", row.left_no) } else { format!("Row {} same", row.left_no) },
                            class: if current() == row.index {
                                if row.changed { "diff-row is-changed is-active" } else { "diff-row is-active" }
                            } else if row.changed {
                                "diff-row is-changed"
                            } else {
                                "diff-row"
                            },
                            div { role: "cell", class: "mark",
                                if row.changed { "changed" } else { "same" }
                            }
                            div { role: "cell", "{row.left_no}: {row.left_text}" }
                            div { role: "cell", "{row.right_no}: {row.right_text}" }
                        }
                    }
                }
            }
            p { id: "diff-status", aria_live: "polite", "{status}" }
        }
    }
}
