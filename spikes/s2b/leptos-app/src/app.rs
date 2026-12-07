// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::rc::Rc;

use leptos::prelude::*;
use spike_s2b_fixtures::{heading, PAN_STEP};

use crate::diff::DiffScreen;
use crate::graph::GraphScreen;
use crate::measure::{self, Actions};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Graph,
    Diff,
}

#[component]
pub fn App() -> impl IntoView {
    let screen = RwSignal::new(Screen::Graph);
    let pan_x = RwSignal::new(0.0_f32);
    let pan_y = RwSignal::new(0.0_f32);
    let zoom = RwSignal::new(1.0_f32);
    let title = heading();

    Effect::new(move |_| {
        let pan_x = pan_x;
        let screen = screen;
        if measure::shell_mode() {
            measure::run_shell(measure::ShellJob {
                page: "leptos",
                pan: Rc::new(move || {
                    pan_x.update(|value| *value += PAN_STEP);
                }),
                show_diff: Rc::new(move || {
                    screen.set(Screen::Diff);
                }),
                show_graph: Rc::new(move || {
                    screen.set(Screen::Graph);
                }),
                peer_href: "../dioxus/index.html",
            });
            return;
        }
        if !measure::measure_mode() {
            return;
        }
        measure::start(Actions {
            pan: Rc::new(move || {
                pan_x.update(|value| *value += PAN_STEP);
            }),
            show_diff: Rc::new(move || {
                screen.set(Screen::Diff);
            }),
        });
    });

    view! {
        <main>
            <h1 id="page-title">{title}</h1>
            <p id="candidate" class="candidate">"Candidate A. Leptos client-side render."</p>
            <nav aria-label="Screens">
                <button id="show-graph" type="button" on:click=move |_| screen.set(Screen::Graph)>
                    "Agent memory graph"
                </button>
                <button id="show-diff" type="button" on:click=move |_| screen.set(Screen::Diff)>
                    "Text diff"
                </button>
            </nav>
            <Show when=move || screen.get() == Screen::Graph>
                <GraphScreen pan_x=pan_x pan_y=pan_y zoom=zoom/>
            </Show>
            <Show when=move || screen.get() == Screen::Diff>
                <DiffScreen/>
            </Show>
            <pre id="spike-measure">"idle"</pre>
        </main>
    }
}
