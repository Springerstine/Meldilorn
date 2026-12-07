// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::rc::Rc;

use dioxus::prelude::*;
use spike_s2b_fixtures::{heading, PAN_STEP};

use crate::diff::DiffScreen;
use crate::graph::GraphScreen;
use crate::measure::{self, Actions};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Graph,
    Diff,
}

pub fn app() -> Element {
    let mut screen = use_signal(|| Screen::Graph);
    let pan_x = use_signal(|| 0.0_f32);
    let pan_y = use_signal(|| 0.0_f32);
    let zoom = use_signal(|| 1.0_f32);
    let title = heading();

    use_effect(move || {
        let pan_x = pan_x;
        let screen = screen;
        if measure::shell_mode() {
            measure::run_shell(measure::ShellJob {
                page: "dioxus",
                pan: Rc::new(move || {
                    let mut pan_x = pan_x;
                    pan_x.set(pan_x() + PAN_STEP);
                }),
                show_diff: Rc::new(move || {
                    let mut screen = screen;
                    screen.set(Screen::Diff);
                }),
                show_graph: Rc::new(move || {
                    let mut screen = screen;
                    screen.set(Screen::Graph);
                }),
                peer_href: "../leptos/index.html",
            });
            return;
        }
        if !measure::measure_mode() {
            return;
        }
        measure::start(Actions {
            pan: Rc::new(move || {
                let mut pan_x = pan_x;
                pan_x.set(pan_x() + PAN_STEP);
            }),
            show_diff: Rc::new(move || {
                let mut screen = screen;
                screen.set(Screen::Diff);
            }),
        });
    });

    rsx! {
        main {
            h1 { id: "page-title", "{title}" }
            p { id: "candidate", class: "candidate", "Candidate C. Dioxus web render." }
            nav { aria_label: "Screens",
                button {
                    id: "show-graph",
                    r#type: "button",
                    onclick: move |_| screen.set(Screen::Graph),
                    "Agent memory graph"
                }
                button {
                    id: "show-diff",
                    r#type: "button",
                    onclick: move |_| screen.set(Screen::Diff),
                    "Text diff"
                }
            }
            if screen() == Screen::Graph {
                GraphScreen { pan_x: pan_x, pan_y: pan_y, zoom: zoom }
            } else {
                DiffScreen {}
            }
            pre { id: "spike-measure", "idle" }
        }
    }
}
