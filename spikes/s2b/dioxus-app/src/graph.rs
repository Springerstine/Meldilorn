// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::OnceLock;

use dioxus::prelude::*;
use spike_s2b_fixtures::{
    apply_graph_command, graph_command_from_key, graph_keys_help, graph_model, graph_status,
    graph_summary, GraphCam, GraphModel,
};

fn model() -> &'static GraphModel {
    static MODEL: OnceLock<GraphModel> = OnceLock::new();
    MODEL.get_or_init(graph_model)
}

fn key_and_shift(event: &Event<KeyboardData>) -> (String, bool) {
    let shift = event.modifiers().shift();
    let name = match event.key() {
        Key::ArrowLeft => "ArrowLeft".to_string(),
        Key::ArrowRight => "ArrowRight".to_string(),
        Key::ArrowUp => "ArrowUp".to_string(),
        Key::ArrowDown => "ArrowDown".to_string(),
        Key::Home => "Home".to_string(),
        Key::End => "End".to_string(),
        Key::Character(text) => text,
        _ => String::new(),
    };
    (name, shift)
}

#[component]
pub fn GraphScreen(
    mut pan_x: Signal<f32>,
    mut pan_y: Signal<f32>,
    mut zoom: Signal<f32>,
) -> Element {
    let mut selected = use_signal(|| 0u32);
    let summary = graph_summary();
    let help = graph_keys_help();
    let transform = format!("translate({} {}) scale({})", pan_x(), pan_y(), zoom());
    let status = graph_status(&model().nodes[selected() as usize]);
    let active = format!("node-{}", selected());
    let edges = model().edges.to_vec();
    let nodes = model().nodes.clone();

    rsx! {
        section { id: "graph-screen",
            p { id: "graph-summary", "{summary}" }
            p { id: "graph-help", "{help}" }
            div {
                id: "graph-view",
                role: "application",
                tabindex: "0",
                aria_label: "Agent and memory graph",
                aria_describedby: "graph-help",
                aria_activedescendant: "{active}",
                onkeydown: move |event| {
                    let (key, shift) = key_and_shift(&event);
                    let Some(cmd) = graph_command_from_key(&key, shift) else {
                        return;
                    };
                    event.prevent_default();
                    let mut cam = GraphCam {
                        pan_x: pan_x(),
                        pan_y: pan_y(),
                        zoom: zoom(),
                        selected: selected(),
                    };
                    apply_graph_command(&mut cam, cmd, model().nodes.len() as u32);
                    pan_x.set(cam.pan_x);
                    pan_y.set(cam.pan_y);
                    zoom.set(cam.zoom);
                    selected.set(cam.selected);
                },
                svg {
                    view_box: "0 0 2200 1800",
                    role: "presentation",
                    g { id: "camera", class: "camera", transform: "{transform}",
                        for edge in edges {
                            line {
                                class: "edge",
                                x1: "{edge.x1}",
                                y1: "{edge.y1}",
                                x2: "{edge.x2}",
                                y2: "{edge.y2}",
                            }
                        }
                        for node in nodes {
                            g {
                                key: "{node.id}",
                                id: "node-{node.id}",
                                role: "img",
                                "aria-label": "{node.name()}",
                                class: if selected() == node.id { "node is-selected" } else { "node" },
                                onclick: move |_| selected.set(node.id),
                                circle { cx: "{node.x}", cy: "{node.y}", r: "16" }
                            }
                        }
                    }
                }
            }
            p { id: "graph-status", aria_live: "polite", "{status}" }
        }
    }
}
