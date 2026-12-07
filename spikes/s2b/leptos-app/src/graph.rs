// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::OnceLock;

use leptos::prelude::*;
use spike_s2b_fixtures::{
    apply_graph_command, graph_command_from_key, graph_keys_help, graph_model, graph_status,
    graph_summary, GraphCam, GraphModel,
};

fn model() -> &'static GraphModel {
    static MODEL: OnceLock<GraphModel> = OnceLock::new();
    MODEL.get_or_init(graph_model)
}

#[component]
pub fn GraphScreen(
    pan_x: RwSignal<f32>,
    pan_y: RwSignal<f32>,
    zoom: RwSignal<f32>,
) -> impl IntoView {
    let selected = RwSignal::new(0u32);
    let summary = graph_summary();
    let help = graph_keys_help();
    let transform = move || {
        format!(
            "translate({} {}) scale({})",
            pan_x.get(),
            pan_y.get(),
            zoom.get()
        )
    };
    let status = move || {
        let id = selected.get() as usize;
        graph_status(&model().nodes[id])
    };
    let active = move || format!("node-{}", selected.get());
    let on_key = move |ev: web_sys::KeyboardEvent| {
        let Some(cmd) = graph_command_from_key(&ev.key(), ev.shift_key()) else {
            return;
        };
        ev.prevent_default();
        let mut cam = GraphCam {
            pan_x: pan_x.get_untracked(),
            pan_y: pan_y.get_untracked(),
            zoom: zoom.get_untracked(),
            selected: selected.get_untracked(),
        };
        apply_graph_command(&mut cam, cmd, model().nodes.len() as u32);
        pan_x.set(cam.pan_x);
        pan_y.set(cam.pan_y);
        zoom.set(cam.zoom);
        selected.set(cam.selected);
    };
    let edges = model()
        .edges
        .iter()
        .copied()
        .map(|edge| {
            view! {
                <line class="edge" x1=edge.x1 y1=edge.y1 x2=edge.x2 y2=edge.y2></line>
            }
        })
        .collect_view();
    let nodes = model()
        .nodes
        .iter()
        .map(|node| {
            let id = node.id;
            let name = node.name();
            let x = node.x;
            let y = node.y;
            view! {
                <g
                    id=format!("node-{id}")
                    role="img"
                    aria-label=name
                    class="node"
                    class:is-selected=move || selected.get() == id
                    on:click=move |_| selected.set(id)
                >
                    <circle cx=x cy=y r="16"></circle>
                </g>
            }
        })
        .collect_view();

    view! {
        <section id="graph-screen">
            <p id="graph-summary">{summary}</p>
            <p id="graph-help">{help}</p>
            <div
                id="graph-view"
                role="application"
                tabindex="0"
                aria-label="Agent and memory graph"
                aria-describedby="graph-help"
                aria-activedescendant=active
                on:keydown=on_key
            >
                <svg viewBox="0 0 2200 1800" role="presentation">
                    <g id="camera" class="camera" transform=transform>
                        {edges}
                        {nodes}
                    </g>
                </svg>
            </div>
            <p id="graph-status" aria-live="polite">{status}</p>
        </section>
    }
}
