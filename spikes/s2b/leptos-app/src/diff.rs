// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::OnceLock;

use leptos::prelude::*;
use spike_s2b_fixtures::{
    apply_diff_command, diff_command_from_key, diff_keys_help, diff_model, diff_status,
    diff_summary, DiffCam, DiffModel,
};

use crate::measure::scroll_into;

fn model() -> &'static DiffModel {
    static MODEL: OnceLock<DiffModel> = OnceLock::new();
    MODEL.get_or_init(diff_model)
}

#[component]
pub fn DiffScreen() -> impl IntoView {
    let current = RwSignal::new(0u32);
    let summary = diff_summary();
    let help = diff_keys_help();
    let left_name = model().left_name;
    let right_name = model().right_name;
    let status = move || {
        let row = &model().rows[current.get() as usize];
        diff_status(row, model().rows.len() as u32)
    };
    let active = move || format!("diff-row-{}", current.get());
    let on_key = move |ev: web_sys::KeyboardEvent| {
        let Some(cmd) = diff_command_from_key(&ev.key()) else {
            return;
        };
        ev.prevent_default();
        let mut cam = DiffCam {
            row: current.get_untracked(),
        };
        apply_diff_command(&mut cam, cmd, model().rows.len() as u32);
        current.set(cam.row);
        scroll_into(&format!("diff-row-{}", cam.row));
    };
    let rows = model()
        .rows
        .iter()
        .map(|row| {
            let index = row.index;
            let changed = row.changed;
            let mark = if changed { "changed" } else { "same" };
            let left = format!("{}: {}", row.left_no, row.left_text);
            let right = format!("{}: {}", row.right_no, row.right_text);
            let label = format!("Row {} {mark}", row.left_no);
            view! {
                <div
                    id=format!("diff-row-{index}")
                    role="row"
                    aria-label=label
                    class="diff-row"
                    class:is-changed=changed
                    class:is-active=move || current.get() == index
                >
                    <div role="cell" class="mark">{mark}</div>
                    <div role="cell">{left}</div>
                    <div role="cell">{right}</div>
                </div>
            }
        })
        .collect_view();

    view! {
        <section id="diff-screen">
            <p id="diff-summary">{summary}</p>
            <p id="diff-help">{help}</p>
            <div
                id="diff-view"
                role="grid"
                tabindex="0"
                aria-label="Side by side text diff"
                aria-describedby="diff-help"
                aria-activedescendant=active
                on:keydown=on_key
            >
                <div role="row" class="diff-head">
                    <div role="columnheader">"Mark"</div>
                    <div role="columnheader">{left_name}</div>
                    <div role="columnheader">{right_name}</div>
                </div>
                <div id="diff-scroll">{rows}</div>
            </div>
            <p id="diff-status" aria-live="polite">{status}</p>
        </section>
    }
}
