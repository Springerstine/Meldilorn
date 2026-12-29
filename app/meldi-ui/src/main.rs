// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

mod advanced;
mod hosted_panel;
mod loop_field;
mod model_picker;
mod persona_panel;
mod screen;
mod tools_panel;

#[cfg(target_arch = "wasm32")]
mod bind;

#[cfg(not(target_arch = "wasm32"))]
use leptos as _;

fn main() {
    #[cfg(target_arch = "wasm32")]
    mount();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let screen = screen::simple_screen(&PageProfiles);
        let depth = loop_field::parse_loop_field("").expect("depth");
        let saved = loop_field::rows_from_list("[]");
        let cleared = loop_field::depth_after_save_or_switch();
        let selected =
            loop_field::depth_for_selected_row(saved.first().and_then(|row| row.loop_depth));
        let shown = loop_field::display_run_error(loop_field::LOOP_DEPTH_UNSUPPORTED);
        let ready = loop_field::readiness_text(&[]);
        let typed = loop_field::offline_view_for_name("", &[], None);
        let hand_cleared = loop_field::clear_hand_flag();
        let unsaved = loop_field::unsaved_readiness();
        let tools = tools_panel::tools_panel(&PageProfiles);
        let persona = persona_panel::persona_screen(&PageProfiles);
        let picker = model_picker::picker_panel(&PageProfiles);
        let hosted = hosted_panel::empty_hosted_panel();
        let hosted_shown = hosted_panel::hosted_panel_from("openai", "gpt-test", "openai/home");
        let hosted_cleared = hosted_panel::clear_hosted_fields();
        let hosted_ready =
            hosted_panel::hosted_panel_ready(false, "openai", "gpt-test", "openai/home");
        let _rule = tools_panel::parse_rule_choice("ask");
        let _kind = model_picker::parse_local_kind("ollama");
        let _hosted_kind = hosted_panel::parse_hosted_kind("openai");
        let _hosted_fields = hosted_panel::parse_hosted_fields("openai", "gpt-test", "openai/home");
        let tools_line = tools_panel::tools_text(&tools.catalog);
        let shown_rule = tools_panel::shown_rule(None, true);
        let kinds = model_picker::local_kinds();
        let picker_controls = model_picker::picker_controls();
        let picker_depth = model_picker::parse_loop_field("");
        let picker_depth_text = model_picker::depth_text(picker.values.loop_depth);
        let save_command = persona_panel::SAVE_COMMAND;
        let graph = advanced::page_graph();
        let rows = advanced::large_diff_fixture();
        let advanced = advanced::advanced_screen(&graph, &rows, 0, 24);
        let starters = loop_field::starters_from_list(
            r#"[{"id":"research","name":"Research","help":"This profile starts a research task on this computer."}]"#,
        );
        let _ = (
            starters
                .first()
                .map(|row| row.id.len() + row.name.len() + row.help.len())
                .unwrap_or(0),
            screen.list_label,
            screen.list_help,
            screen.profiles.len(),
            screen.editor_label,
            screen.editor_help,
            screen.controls.len(),
            screen.controls[0].label,
            screen.controls[0].help,
            screen.values.name.len(),
            advanced.graph_label,
            advanced.graph_help,
            advanced.diff_label,
            advanced.diff_help,
            advanced.diff_lines.len(),
            advanced.diff_total,
            advanced.current_step.len(),
            advanced.node_ids.len(),
            advanced.diff_total,
            advanced::section_ids(false).len(),
            advanced.current_step.len(),
            loop_field::depth_text(depth).len(),
            loop_field::status_label("runtime-default").len(),
            saved.len(),
            saved
                .first()
                .map(|row| row.id.len() + row.label.len())
                .unwrap_or(0),
            cleared.len(),
            selected.len(),
            shown.len(),
            ready.len(),
            typed.1.len(),
            hand_cleared.is_none() as usize,
            unsaved.len(),
            tools.catalog.len(),
            tools.policy.len(),
            tools.catalog_label.len() + tools.catalog_help.len(),
            tools.policy_label.len() + tools.policy_help.len(),
            tools
                .catalog
                .first()
                .map(|row| {
                    row.permission_text.len()
                        + row.enable_label.len()
                        + row.enable_help.len()
                        + row.stays_on_this_computer as usize
                })
                .unwrap_or(0),
            tools
                .policy
                .first()
                .map(|row| row.rule_label.len() + row.rule_help.len() + row.stored_text.len())
                .unwrap_or(0),
            persona.label.len() + persona.help.len(),
            persona.prompt.label.len() + persona.prompt.help.len(),
            persona.persona.label.len() + persona.persona.help.len(),
            persona.save_label.len() + persona.save_help.len(),
            persona.values.prompt.len() + persona.values.persona.len(),
            picker.label.len() + picker.help.len() + picker.controls.len() + picker.kinds.len(),
            picker.controls[0].label.len() + picker.controls[0].help.len(),
            picker.values.kind.len() + picker.values.name.len() + picker.values.endpoint_url.len(),
            hosted.label.len() + hosted.help.len() + hosted.controls.len() + hosted.kinds.len(),
            hosted.values.kind.len() + hosted.values.name.len() + hosted.values.key_name.len(),
            hosted.controls[0].label.len() + hosted.controls[0].help.len(),
            hosted_shown.values.key_name.len()
                + hosted_cleared.key_name.len()
                + hosted_ready as usize,
            persona.save_command.len(),
            tools_line.len(),
            shown_rule.as_str().len(),
            kinds.len(),
            picker_controls.len(),
            picker_depth.is_ok() as usize,
            picker_depth_text.len(),
            save_command.len(),
        );
        println!("meldi-ui: build this crate for wasm32-unknown-unknown.");
    }
}

#[cfg(target_arch = "wasm32")]
fn mount() {
    leptos::mount::mount_to_body(App);
}

#[cfg(target_arch = "wasm32")]
#[leptos::prelude::component]
fn App() -> impl leptos::prelude::IntoView {
    use bind::{
        app_version, copy_profile, deny_profile, diff_versions, export_profile, import_profile,
        list_versions, pin_module, resume_profile, rollback_profile, run_profile, save_profile,
        set_memory_mode,
    };
    use leptos::prelude::*;
    use wasm_bindgen_futures::spawn_local;

    let screen = screen::simple_screen(&PageProfiles);
    let tools_view = tools_panel::tools_panel(&PageProfiles);
    let persona_view = persona_panel::persona_screen(&PageProfiles);
    let picker_view = model_picker::picker_panel(&PageProfiles);
    let hosted_view = hosted_panel::hosted_panel_from("", "", "");
    let _tools_line = tools_panel::tools_text(&tools_view.catalog);
    let _shown = tools_panel::shown_rule(None, true);
    let _kinds = model_picker::local_kinds();
    let _depth_text = model_picker::depth_text(picker_view.values.loop_depth);
    let _save_command = persona_view.save_command;
    let graph = advanced::page_graph();
    let diff_rows = advanced::large_diff_fixture();
    let advanced = advanced::advanced_screen(&graph, &diff_rows, 0, 24);
    let diff_lines = advanced.diff_lines.clone();
    let simple_ids = advanced::section_ids(false);
    let (advanced_on, set_advanced) = signal(false);
    let (version, set_version) = signal(String::new());
    let (saved, set_saved) = signal(Vec::<loop_field::ListedProfile>::new());
    let (profile_name, set_profile_name) = signal(String::new());
    let (model_kind, set_model_kind) = signal(String::from("ollama"));
    let (model_name, set_model_name) = signal(String::new());
    let (prompt, set_prompt) = signal(String::new());
    let (loop_depth, set_loop_depth) = signal(String::new());
    let (answer, set_answer) = signal(String::new());
    let (loop_status, set_loop_status) = signal(String::new());
    let (run_error, set_run_error) = signal(String::new());
    let (pause_tool, set_pause_tool) = signal(String::new());
    let (pause_input, set_pause_input) = signal(String::new());
    let (export_text, set_export_text) = signal(String::new());
    let (import_text, set_import_text) = signal(String::new());
    let (module_id, set_module_id) = signal(String::new());
    let (module_version, set_module_version) = signal(String::new());
    let (copy_to, set_copy_to) = signal(String::new());
    let (save_copy_id, set_save_copy_id) = signal(String::new());
    let (save_conflict, set_save_conflict) = signal(false);
    let (from_version, set_from_version) = signal(String::new());
    let (to_version, set_to_version) = signal(String::new());
    let (rollback_version, set_rollback_version) = signal(String::new());
    let (version_text, set_version_text) = signal(String::new());
    let (diff_text, set_diff_text) = signal(String::new());
    let (starters, set_starters) = signal(Vec::<loop_field::ListedStarter>::new());
    spawn_local(async move {
        let text = match app_version().await {
            Ok(value) => value.as_string().unwrap_or_default(),
            Err(_) => String::from("The desktop shell did not answer."),
        };
        set_version.set(text);
    });
    spawn_local(async move {
        set_saved.set(load_saved().await);
    });
    spawn_local(async move {
        set_starters.set(load_starters().await);
    });
    let name = screen.values.name.clone();
    let model = screen.values.model_name.clone();
    let (tools, set_tools) = signal(screen.values.tools.clone());
    let (memory_mode_value, set_memory_mode_value) = signal(screen.values.memory_mode.clone());
    let (share_receiver, set_share_receiver) = signal(String::new());
    let (share_scope, set_share_scope) = signal(String::new());
    let (share_confirm, set_share_confirm) = signal(false);
    let (share_state, set_share_state) = signal(String::from("none"));
    let (memory_notes, set_memory_notes) = signal(String::from("{\"notes\":[]}"));
    let (memory_export, set_memory_export) = signal(String::new());
    let (offline_only, set_offline_only) = signal(screen.values.offline_only);
    let (hand_flag, set_hand_flag) = signal(None::<bool>);
    let (readiness, set_readiness) = signal(loop_field::unsaved_readiness());
    let (saved_prompt, set_saved_prompt) = signal(persona_view.values.prompt.clone());
    let (saved_persona, set_saved_persona) = signal(persona_view.values.persona.clone());
    let (catalog_rows, set_catalog_rows) = signal(tools_view.catalog.clone());
    let (policy_rows, set_policy_rows) = signal(tools_view.policy.clone());
    let (endpoint_url, set_endpoint_url) = signal(picker_view.values.endpoint_url.clone());
    let (hosted_kind, set_hosted_kind) = signal(hosted_view.values.kind.clone());
    let (hosted_name, set_hosted_name) = signal(hosted_view.values.name.clone());
    let (hosted_key_name, set_hosted_key_name) = signal(hosted_view.values.key_name.clone());
    let (policy_choice, set_policy_choice) = signal(String::from("ask"));
    view! {
        <main>
            <button id="mode" on:click=move |_| set_advanced.update(|on| *on = !*on)>
                "Advanced"
            </button>
            <p id="mode-sections">{simple_ids.len()}</p>
            <Show when=move || advanced_on.get()>
                <section id="workflow">
                    <h1>{advanced.graph_label}</h1>
                    <p>{advanced.graph_help}</p>
                    <p>{advanced.current_step.clone()}</p>
                    <p>{advanced.node_ids.len()}</p>
                    <p>{advanced.diff_total}</p>
                </section>
                <section id="diff">
                    <h1>{advanced.diff_label}</h1>
                    <p>{advanced.diff_help}</p>
                    <ul>
                        {diff_lines
                            .clone()
                            .into_iter()
                            .map(|line| view! { <li>{line}</li> })
                            .collect_view()}
                    </ul>
                </section>
                <section id="loop-depth">
                    <h1>"Loop depth"</h1>
                    <p>"Leave this empty for the runtime default. A whole number from 1 to 8 sets the depth."</p>
                    <label for="loop-depth-value">"Loop depth"</label>
                    <input id="loop-depth-value" type="text" prop:value=move || loop_depth.get() on:input=move |ev| set_loop_depth.set(event_target_value(&ev))/>
                    <button id="clear-loop-depth" on:click=move |_| set_loop_depth.set(loop_field::depth_text(None))>
                        "Runtime default"
                    </button>
                </section>
            </Show>
            <section id="starters">
                <h1>"Starters"</h1>
                <p>"These starters save a profile on this computer."</p>
                <ul id="starter-list">
                    {move || {
                        starters
                            .get()
                            .into_iter()
                            .map(|row| {
                                let id = row.id.clone();
                                view! {
                                    <li>
                                        <button type="button" on:click=move |_| start_starter(id.clone(), set_saved, set_profile_name, set_offline_only, set_readiness, set_run_error, set_catalog_rows, set_policy_rows, set_saved_prompt, set_saved_persona, set_model_kind, set_model_name, set_loop_depth, set_endpoint_url, set_hosted_kind, set_hosted_name, set_hosted_key_name, set_tools)>{row.name.clone()}</button>
                                        <p>{row.help.clone()}</p>
                                    </li>
                                }
                            })
                            .collect_view()
                    }}
                </ul>
            </section>
            <section id="profile-list">
                <h1>{screen.list_label}</h1>
                <p>{screen.list_help}</p>
                <ul id="saved-profiles">
                    {move || {
                        saved
                            .get()
                            .into_iter()
                            .map(|row| {
                                let id = row.id.clone();
                                let label = row.label.clone();
                                let depth = row.loop_depth;
                                let offline = row.offline_only;
                                let needs = row.needs_network.clone();
                                view! {
                                    <li>
                                        <button type="button" on:click=move |_| {
                                            set_profile_name.set(id.clone());
                                            set_loop_depth.set(loop_field::depth_for_selected_row(depth));
                                            set_offline_only.set(offline);
                                            set_hand_flag.set(loop_field::clear_hand_flag());
                                            set_readiness.set(loop_field::readiness_text(&needs));
                                            let load_id = id.clone();
                                            spawn_local(async move {
                                                set_memory_mode_value.set(load_memory_mode(&load_id).await);
                                                set_share_state.set(load_share_state(&load_id).await);
                                                load_controls(
                                                    &load_id,
                                                    set_catalog_rows,
                                                    set_policy_rows,
                                                    set_saved_prompt,
                                                    set_saved_persona,
                                                    set_model_kind,
                                                    set_model_name,
                                                    set_loop_depth,
                                                    set_endpoint_url,
                                                    set_hosted_kind,
                                                    set_hosted_name,
                                                    set_hosted_key_name,
                                                    set_tools,
                                                    set_run_error,
                                                )
                                                .await;
                                            });
                                        }>{label}</button>
                                    </li>
                                }
                            })
                            .collect_view()
                    }}
                </ul>
            </section>
            <section id="model-run">
                <label for="profile-name">"Name"</label>
                <input id="profile-name" type="text" prop:value=move || profile_name.get() on:input=move |ev| {
                    let name = event_target_value(&ev);
                    let (flag, text) =
                        loop_field::offline_view_for_name(&name, &saved.get(), hand_flag.get());
                    set_profile_name.set(name);
                    set_offline_only.set(flag);
                    set_readiness.set(text);
                }/>
                <label for="model-kind">"Model kind"</label>
                <select id="model-kind" on:change=move |ev| set_model_kind.set(event_target_value(&ev))>
                    <option value="ollama">"ollama"</option>
                    <option value="llama_cpp">"llama_cpp"</option>
                </select>
                <label for="model-name">"Model name"</label>
                <input id="model-name" type="text" on:input=move |ev| set_model_name.set(event_target_value(&ev))/>
                <button id="save-profile" on:click=move |_| {
                    let id = profile_name.get();
                    let kind = model_kind.get();
                    let model = model_name.get();
                    let depth = loop_depth.get();
                    let tool_text = tools.get();
                    let offline_text = if offline_only.get() { "true" } else { "false" };
                    if let Err(err) = loop_field::parse_loop_field(&depth) {
                        set_run_error.set(err.to_string());
                        return;
                    }
                    spawn_local(async move {
                        match save_profile(&id, &id, &kind, &model, &depth, &tool_text, "", "", offline_text).await {
                            Ok(_) => {
                                set_save_conflict.set(false);
                                set_loop_depth.set(loop_field::depth_after_save_or_switch());
                                let rows = load_saved().await;
                                apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                set_saved.set(rows);
                                set_run_error.set(String::new());
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                if raw.contains("an outside edit stops this save") {
                                    set_save_conflict.set(true);
                                    set_run_error.set(String::from("An outside edit stops this save."));
                                } else if raw.contains("the profile id is not allowed") {
                                    set_save_conflict.set(false);
                                    set_run_error.set(String::from("The profile id is not allowed."));
                                } else {
                                    set_save_conflict.set(false);
                                    set_run_error.set(String::from("The profile was not saved."));
                                }
                            }
                        }
                    });
                }>"Save"</button>
                {move || save_conflict.get().then(|| view! {
                    <p>"Keep mine writes the profile on this page."</p>
                    <button id="keep-mine" on:click=move |_| {
                        let id = profile_name.get();
                        let kind = model_kind.get();
                        let model = model_name.get();
                        let depth = loop_depth.get();
                        let tool_text = tools.get();
                        let offline_text = if offline_only.get() { "true" } else { "false" };
                        spawn_local(async move {
                            match save_profile(&id, &id, &kind, &model, &depth, &tool_text, "Keep mine", "", offline_text).await {
                                Ok(_) => {
                                    set_save_conflict.set(false);
                                    set_loop_depth.set(loop_field::depth_after_save_or_switch());
                                    let rows = load_saved().await;
                                    apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                    set_saved.set(rows);
                                    set_run_error.set(String::new());
                                }
                                Err(err) => {
                                    let raw = err.as_string().unwrap_or_default();
                                    if raw.contains("the profile lock is not allowed") {
                                        set_run_error.set(String::from("The profile lock is not allowed."));
                                    } else if raw.contains("a save choice needs an outside edit") {
                                        set_run_error.set(String::from("A save choice needs an outside edit."));
                                    } else {
                                        set_run_error.set(String::from("The profile was not saved."));
                                    }
                                }
                            }
                        });
                    }>"Keep mine"</button>
                    <p>"Keep theirs writes the profile that is on disk."</p>
                    <button id="keep-theirs" on:click=move |_| {
                        let id = profile_name.get();
                        let kind = model_kind.get();
                        let model = model_name.get();
                        let depth = loop_depth.get();
                        let tool_text = tools.get();
                        let offline_text = if offline_only.get() { "true" } else { "false" };
                        spawn_local(async move {
                            match save_profile(&id, &id, &kind, &model, &depth, &tool_text, "Keep theirs", "", offline_text).await {
                                Ok(_) => {
                                    set_save_conflict.set(false);
                                    set_loop_depth.set(loop_field::depth_after_save_or_switch());
                                    let rows = load_saved().await;
                                    apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                    set_saved.set(rows);
                                    load_controls(
                                        &id,
                                        set_catalog_rows,
                                        set_policy_rows,
                                        set_saved_prompt,
                                        set_saved_persona,
                                        set_model_kind,
                                        set_model_name,
                                        set_loop_depth,
                                        set_endpoint_url,
                                        set_hosted_kind,
                                        set_hosted_name,
                                        set_hosted_key_name,
                                        set_tools,
                                        set_run_error,
                                    )
                                    .await;
                                }
                                Err(err) => {
                                    let raw = err.as_string().unwrap_or_default();
                                    if raw.contains("the profile lock is not allowed") {
                                        set_run_error.set(String::from("The profile lock is not allowed."));
                                    } else if raw.contains("a save choice needs an outside edit") {
                                        set_run_error.set(String::from("A save choice needs an outside edit."));
                                    } else {
                                        set_run_error.set(String::from("The profile was not saved."));
                                    }
                                }
                            }
                        });
                    }>"Keep theirs"</button>
                    <label for="save-copy-id">"Save as copy name"</label>
                    <input id="save-copy-id" type="text" on:input=move |ev| set_save_copy_id.set(event_target_value(&ev))/>
                    <p>"Save as copy writes a new profile and leaves the open profile in place."</p>
                    <button id="save-as-copy" on:click=move |_| {
                        let id = profile_name.get();
                        let kind = model_kind.get();
                        let model = model_name.get();
                        let depth = loop_depth.get();
                        let tool_text = tools.get();
                        let copy_id = save_copy_id.get();
                        let offline_text = if offline_only.get() { "true" } else { "false" };
                        spawn_local(async move {
                            match save_profile(&id, &id, &kind, &model, &depth, &tool_text, "Save as copy", &copy_id, offline_text).await {
                                Ok(_) => {
                                    set_save_conflict.set(false);
                                    let rows = load_saved().await;
                                    apply_saved_offline(&copy_id, &rows, set_offline_only, set_readiness);
                                    set_saved.set(rows);
                                    set_run_error.set(String::new());
                                }
                                Err(err) => {
                                    let raw = err.as_string().unwrap_or_default();
                                    if raw.contains("the profile id is not allowed") {
                                        set_run_error.set(String::from("The profile id is not allowed."));
                                    } else if raw.contains("the profile is already saved") {
                                        set_run_error.set(String::from("The profile is already saved."));
                                    } else if raw.contains("the copy uses the same profile id") {
                                        set_run_error.set(String::from("The copy uses the same profile id."));
                                    } else {
                                        set_run_error.set(String::from("The profile was not saved."));
                                    }
                                }
                            }
                        });
                    }>"Save as copy"</button>
                })}
                <button id="export-profile" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match export_profile(&id).await {
                            Ok(value) => {
                                set_export_text.set(value.as_string().unwrap_or_default());
                                set_run_error.set(String::new());
                            }
                            Err(_) => set_run_error.set(String::from("The profile was not exported.")),
                        }
                    });
                }>"Export"</button>
                <label for="export-text">"Export text"</label>
                <input id="export-text" type="text" prop:value=move || export_text.get()/>
                <label for="import-text">"Import text"</label>
                <input id="import-text" type="text" on:input=move |ev| set_import_text.set(event_target_value(&ev))/>
                <button id="import-profile" on:click=move |_| {
                    let bundle = import_text.get();
                    spawn_local(async move {
                        match import_profile(&bundle).await {
                            Ok(_) => {
                                let rows = load_saved().await;
                                let id = profile_name.get();
                                apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                set_saved.set(rows);
                                set_run_error.set(String::new());
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                if raw.contains("the profile is already saved") {
                                    set_run_error.set(String::from("The profile is already saved."));
                                } else if raw.contains("the profile carries secret names") {
                                    set_run_error.set(String::from(
                                        "This profile carries secret names.",
                                    ));
                                } else {
                                    set_run_error.set(String::from("The profile was not imported."));
                                }
                            }
                        }
                    });
                }>"Import"</button>
                <label for="module-id">"Module id"</label>
                <input id="module-id" type="text" on:input=move |ev| set_module_id.set(event_target_value(&ev))/>
                <label for="module-version">"Module version"</label>
                <input id="module-version" type="text" on:input=move |ev| set_module_version.set(event_target_value(&ev))/>
                <button id="pin-module" on:click=move |_| {
                    let id = profile_name.get();
                    let module = module_id.get();
                    let version = module_version.get();
                    spawn_local(async move {
                        match pin_module(&id, &module, &version).await {
                            Ok(_) => set_run_error.set(String::new()),
                            Err(_) => set_run_error.set(String::from("The module was not pinned.")),
                        }
                    });
                }>"Pin"</button>
                <h1>"Versions"</h1>
                <p>"This list shows the saved versions of the open profile."</p>
                <button id="list-versions" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match list_versions(&id).await {
                            Ok(value) => {
                                set_version_text.set(value.as_string().unwrap_or_default());
                                set_run_error.set(String::new());
                            }
                            Err(_) => set_run_error.set(String::from("The versions were not listed.")),
                        }
                    });
                }>"List versions"</button>
                <p id="version-text">{move || version_text.get()}</p>
                <label for="from-version">"From version"</label>
                <input id="from-version" type="text" on:input=move |ev| set_from_version.set(event_target_value(&ev))/>
                <label for="to-version">"To version"</label>
                <input id="to-version" type="text" on:input=move |ev| set_to_version.set(event_target_value(&ev))/>
                <button id="diff-versions" on:click=move |_| {
                    let id = profile_name.get();
                    let from = from_version.get();
                    let to = to_version.get();
                    spawn_local(async move {
                        match diff_versions(&id, &from, &to).await {
                            Ok(value) => {
                                set_diff_text.set(value.as_string().unwrap_or_default());
                                set_run_error.set(String::new());
                            }
                            Err(_) => set_run_error.set(String::from("The change was not shown.")),
                        }
                    });
                }>"Show the change"</button>
                <p id="diff-text">{move || diff_text.get()}</p>
                <label for="rollback-version">"Earlier version"</label>
                <input id="rollback-version" type="text" on:input=move |ev| set_rollback_version.set(event_target_value(&ev))/>
                <p>"This restores an earlier version and keeps the later versions."</p>
                <button id="rollback-profile" on:click=move |_| {
                    let id = profile_name.get();
                    let version = rollback_version.get();
                    spawn_local(async move {
                        match rollback_profile(&id, &version).await {
                            Ok(value) => {
                                let rows = load_saved().await;
                                apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                set_saved.set(rows);
                                let load_failed = load_controls(
                                    &id,
                                    set_catalog_rows,
                                    set_policy_rows,
                                    set_saved_prompt,
                                    set_saved_persona,
                                    set_model_kind,
                                    set_model_name,
                                    set_loop_depth,
                                    set_endpoint_url,
                                    set_hosted_kind,
                                    set_hosted_name,
                                    set_hosted_key_name,
                                    set_tools,
                                    set_run_error,
                                )
                                .await;
                                let next = if value.as_bool() == Some(true) {
                                    "Offline only stayed on."
                                } else {
                                    ""
                                };
                                set_run_error.set(error_after_reload(
                                    load_failed,
                                    CONTROLS_READ_ERROR,
                                    next,
                                ));
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                if raw.contains("an outside edit stops this save") {
                                    set_run_error.set(String::from("An outside edit stops this save."));
                                } else {
                                    set_run_error.set(String::from("The profile was not restored."));
                                }
                            }
                        }
                    });
                }>"Roll back"</button>
                <label for="copy-to">"Copy to"</label>
                <input id="copy-to" type="text" on:input=move |ev| set_copy_to.set(event_target_value(&ev))/>
                <p>"This copies the open profile to a new name."</p>
                <button id="copy-profile" on:click=move |_| {
                    let from = profile_name.get();
                    let to = copy_to.get();
                    spawn_local(async move {
                        match copy_profile(&from, &to).await {
                            Ok(_) => {
                                let rows = load_saved().await;
                                apply_saved_offline(&from, &rows, set_offline_only, set_readiness);
                                set_saved.set(rows);
                                set_run_error.set(String::new());
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                if raw.contains("the profile id is not allowed") {
                                    set_run_error.set(String::from("The profile id is not allowed."));
                                } else if raw.contains("the profile is already saved") {
                                    set_run_error.set(String::from("The profile is already saved."));
                                } else {
                                    set_run_error.set(String::from("The profile was not copied."));
                                }
                            }
                        }
                    });
                }>"Copy"</button>
                <h1>"Network needs"</h1>
                <p id="offline-readiness">{move || readiness.get()}</p>
                <section id="tools-panel">
                    <h1>{tools_view.catalog_label}</h1>
                    <p>{tools_view.catalog_help}</p>
                    <ul id="tool-catalog">
                        {move || {
                            catalog_rows
                                .get()
                                .into_iter()
                                .map(|row| {
                                    let name = row.name.clone();
                                    let enabled = row.enabled;
                                    let next = if enabled { "false" } else { "true" };
                                    view! {
                                        <li>
                                            <p>{row.name.clone()}</p>
                                            <p>{row.permission_text.clone()}</p>
                                            <p>{row.enable_help}</p>
                                            <button type="button" on:click=move |_| {
                                                let id = profile_name.get();
                                                let tool = name.clone();
                                                spawn_local(async move {
                                                    match bind::save_tool_enabled(&id, &tool, next).await {
                                                        Ok(_) => {
                                                            let load_failed = load_controls(
                                                                &id,
                                                                set_catalog_rows,
                                                                set_policy_rows,
                                                                set_saved_prompt,
                                                                set_saved_persona,
                                                                set_model_kind,
                                                                set_model_name,
                                                                set_loop_depth,
                                                                set_endpoint_url,
                                                                set_hosted_kind,
                                                                set_hosted_name,
                                                                set_hosted_key_name,
                                                                set_tools,
                                                                set_run_error,
                                                            )
                                                            .await;
                                                            set_run_error.set(error_after_reload(
                                                                load_failed,
                                                                CONTROLS_READ_ERROR,
                                                                "",
                                                            ));
                                                        }
                                                        Err(_) => set_run_error.set(String::from("The tool was not saved.")),
                                                    }
                                                });
                                            }>{if enabled { "Disable" } else { row.enable_label }}</button>
                                        </li>
                                    }
                                })
                                .collect_view()
                        }}
                    </ul>
                    <h1>{tools_view.policy_label}</h1>
                    <p>{tools_view.policy_help}</p>
                    <label for="policy-rule">"Rule"</label>
                    <select id="policy-rule" on:change=move |ev| set_policy_choice.set(event_target_value(&ev))>
                        <option value="allow">"allow"</option>
                        <option value="ask">"ask"</option>
                        <option value="deny">"deny"</option>
                    </select>
                    <ul id="policy-rules">
                        {move || {
                            policy_rows
                                .get()
                                .into_iter()
                                .map(|row| {
                                    let tool = row.tool.clone();
                                    view! {
                                        <li>
                                            <p>{row.tool.clone()}</p>
                                            <p>{row.rule_help}</p>
                                            <p>{if row.stored_text.is_empty() { String::from("No stored rule.") } else { row.stored_text.clone() }}</p>
                                            <button type="button" on:click=move |_| {
                                                let id = profile_name.get();
                                                let name = tool.clone();
                                                let rule = policy_choice.get();
                                                spawn_local(async move {
                                                    if tools_panel::parse_rule_choice(&rule).is_err() {
                                                        set_run_error.set(String::from("The policy rule is not allowed."));
                                                        return;
                                                    }
                                                    match bind::save_policy_rule(&id, &name, &rule).await {
                                                        Ok(_) => {
                                                            let load_failed = load_controls(
                                                                &id,
                                                                set_catalog_rows,
                                                                set_policy_rows,
                                                                set_saved_prompt,
                                                                set_saved_persona,
                                                                set_model_kind,
                                                                set_model_name,
                                                                set_loop_depth,
                                                                set_endpoint_url,
                                                                set_hosted_kind,
                                                                set_hosted_name,
                                                                set_hosted_key_name,
                                                                set_tools,
                                                                set_run_error,
                                                            )
                                                            .await;
                                                            set_run_error.set(error_after_reload(
                                                                load_failed,
                                                                CONTROLS_READ_ERROR,
                                                                "",
                                                            ));
                                                        }
                                                        Err(_) => set_run_error.set(String::from("The policy rule was not saved.")),
                                                    }
                                                });
                                            }>"Save rule"</button>
                                        </li>
                                    }
                                })
                                .collect_view()
                        }}
                    </ul>
                </section>
                <section id="persona-panel">
                    <h1>{persona_view.label}</h1>
                    <p>{persona_view.help}</p>
                    <label for="saved-prompt">{persona_view.prompt.label}</label>
                    <p>{persona_view.prompt.help}</p>
                    <input id="saved-prompt" type="text" prop:value=move || saved_prompt.get() on:input=move |ev| set_saved_prompt.set(event_target_value(&ev))/>
                    <label for="saved-persona">{persona_view.persona.label}</label>
                    <p>{persona_view.persona.help}</p>
                    <input id="saved-persona" type="text" prop:value=move || saved_persona.get() on:input=move |ev| set_saved_persona.set(event_target_value(&ev))/>
                    <p>{persona_view.save_help}</p>
                    <button id="save-persona" on:click=move |_| {
                        let id = profile_name.get();
                        let prompt_text = saved_prompt.get();
                        let persona_text = saved_persona.get();
                        spawn_local(async move {
                            match bind::save_persona(&id, &prompt_text, &persona_text).await {
                                Ok(_) => set_run_error.set(String::new()),
                                Err(_) => set_run_error.set(String::from("The prompt and persona were not saved.")),
                            }
                        });
                    }>{persona_view.save_label}</button>
                </section>
                <section id="model-picker">
                    <h1>{picker_view.label}</h1>
                    <p>{picker_view.help}</p>
                    <label for="picker-kind">{picker_view.controls[0].label}</label>
                    <p>{picker_view.controls[0].help}</p>
                    <select id="picker-kind" on:change=move |ev| set_model_kind.set(event_target_value(&ev))>
                        {picker_view.kinds.iter().copied().map(|kind| view! { <option value=kind>{kind}</option> }).collect_view()}
                    </select>
                    <label for="picker-name">{picker_view.controls[1].label}</label>
                    <p>{picker_view.controls[1].help}</p>
                    <input id="picker-name" type="text" prop:value=move || model_name.get() on:input=move |ev| set_model_name.set(event_target_value(&ev))/>
                    <label for="picker-depth">{picker_view.controls[2].label}</label>
                    <p>{picker_view.controls[2].help}</p>
                    <input id="picker-depth" type="text" prop:value=move || loop_depth.get() on:input=move |ev| set_loop_depth.set(event_target_value(&ev))/>
                    <label for="picker-endpoint">{picker_view.controls[3].label}</label>
                    <p>{picker_view.controls[3].help}</p>
                    <input id="picker-endpoint" type="text" prop:value=move || endpoint_url.get() on:input=move |ev| set_endpoint_url.set(event_target_value(&ev))/>
                    <button id="save-model-picker" on:click=move |_| {
                        let id = profile_name.get();
                        let kind = model_kind.get();
                        let name = model_name.get();
                        let depth = loop_depth.get();
                        let endpoint = endpoint_url.get();
                        spawn_local(async move {
                            if model_picker::parse_local_kind(&kind).is_err() {
                                set_run_error.set(String::from("The model kind is not known."));
                                return;
                            }
                            if model_picker::parse_loop_field(&depth).is_err() {
                                set_run_error.set(String::from("The loop depth is not allowed."));
                                return;
                            }
                            match bind::save_model_picker(&id, &kind, &name, &depth, &endpoint).await {
                                Ok(_) => {
                                    let rows = load_saved().await;
                                    apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                    set_saved.set(rows);
                                    set_run_error.set(String::new());
                                }
                                Err(_) => set_run_error.set(String::from("The model was not saved.")),
                            }
                        });
                    }>"Save model"</button>
                </section>
                <section id="hosted-panel">
                    <h1>{hosted_view.label}</h1>
                    <p>{hosted_view.help}</p>
                    <p>{hosted_panel::HOSTED_KEY_NAME_ONLY}</p>
                    <label for="hosted-kind">{hosted_view.controls[0].label}</label>
                    <p>{hosted_view.controls[0].help}</p>
                    <select id="hosted-kind" on:change=move |ev| set_hosted_kind.set(event_target_value(&ev))>
                        {hosted_view.kinds.iter().copied().map(|kind| view! { <option value=kind>{kind}</option> }).collect_view()}
                    </select>
                    <label for="hosted-name">{hosted_view.controls[1].label}</label>
                    <p>{hosted_view.controls[1].help}</p>
                    <input id="hosted-name" type="text" prop:value=move || hosted_name.get() on:input=move |ev| set_hosted_name.set(event_target_value(&ev))/>
                    <label for="hosted-key-name">{hosted_view.controls[2].label}</label>
                    <p>{hosted_view.controls[2].help}</p>
                    <input id="hosted-key-name" type="text" prop:value=move || hosted_key_name.get() on:input=move |ev| set_hosted_key_name.set(event_target_value(&ev))/>
                    <button id="save-hosted-model" on:click=move |_| {
                        let id = profile_name.get();
                        let kind = hosted_kind.get();
                        let name = hosted_name.get();
                        let key_name = hosted_key_name.get();
                        spawn_local(async move {
                            if hosted_panel::parse_hosted_kind(&kind).is_err() {
                                set_run_error.set(String::from("The hosted kind is not known."));
                                return;
                            }
                            if hosted_panel::parse_hosted_fields(&kind, &name, &key_name).is_err() {
                                set_run_error.set(String::from("The hosted model is not allowed."));
                                return;
                            }
                            if !hosted_panel::hosted_panel_ready(offline_only.get(), &kind, &name, &key_name) {
                                set_run_error.set(String::from("This profile stays on this computer."));
                                return;
                            }
                            match bind::save_hosted_picker(&id, &kind, &name, &key_name).await {
                                Ok(_) => {
                                    let rows = load_saved().await;
                                    apply_saved_offline(&id, &rows, set_offline_only, set_readiness);
                                    set_saved.set(rows);
                                    let (local_kind, local_name, depth, endpoint) =
                                        cleared_picker_fields();
                                    set_model_kind.set(local_kind);
                                    set_model_name.set(local_name);
                                    set_loop_depth.set(depth);
                                    set_endpoint_url.set(endpoint);
                                    set_run_error.set(String::new());
                                }
                                Err(_) => set_run_error.set(String::from("The hosted model was not saved.")),
                            }
                        });
                    }>"Save hosted model"</button>
                </section>
                <label for="prompt">"Prompt"</label>
                <p>"This is the prompt for this run. It is not the saved profile prompt."</p>
                <input id="prompt" type="text" on:input=move |ev| set_prompt.set(event_target_value(&ev))/>
                <button id="run-profile" on:click=move |_| {
                    let id = profile_name.get();
                    let prompt = prompt.get();
                    spawn_local(async move {
                        match run_profile(&id, &prompt).await {
                            Ok(value) => {
                                let raw = value.as_string().unwrap_or_default();
                                if let Some((tool, input)) = meldi_core::decode_pause_view(&raw) {
                                    set_pause_tool.set(tool);
                                    set_pause_input.set(input);
                                    set_answer.set(String::new());
                                    set_run_error.set(String::from("the workflow is paused"));
                                } else {
                                    match meldi_core::decode_run_view(&raw) {
                                        Some((text, status)) => {
                                            set_pause_tool.set(String::new());
                                            set_pause_input.set(String::new());
                                            set_answer.set(text);
                                            set_loop_status
                                                .set(loop_field::status_label(&status).to_string());
                                            set_run_error.set(String::new());
                                        }
                                        None => {
                                            set_run_error
                                                .set(String::from("The model did not answer."));
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                set_answer.set(String::new());
                                set_loop_status.set(String::new());
                                set_run_error.set(loop_field::display_run_error(&raw));
                            }
                        }
                    });
                }>"Run"</button>
                <p id="answer">{move || answer.get()}</p>
                <p id="loop-status">{move || loop_status.get()}</p>
                <p id="run-error">{move || run_error.get()}</p>
                <button id="approve-tool" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match resume_profile(&id).await {
                            Ok(value) => {
                                let raw = value.as_string().unwrap_or_default();
                                if let Some((tool, input)) = meldi_core::decode_pause_view(&raw) {
                                    set_pause_tool.set(tool);
                                    set_pause_input.set(input);
                                    set_run_error.set(String::from("the workflow is paused"));
                                } else {
                                    match meldi_core::decode_run_view(&raw) {
                                        Some((text, status)) => {
                                            set_pause_tool.set(String::new());
                                            set_pause_input.set(String::new());
                                            set_answer.set(text);
                                            set_loop_status
                                                .set(loop_field::status_label(&status).to_string());
                                            set_run_error.set(String::new());
                                        }
                                        None => {
                                            set_run_error
                                                .set(String::from("The model did not answer."));
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                set_run_error.set(loop_field::display_run_error(&raw));
                            }
                        }
                    });
                }>"Approve"</button>
                <p id="pause-tool">{move || pause_tool.get()}</p>
                <p id="pause-input">{move || pause_input.get()}</p>
                <button id="deny-tool" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match deny_profile(&id).await {
                            Ok(_) => {
                                set_pause_tool.set(String::new());
                                set_pause_input.set(String::new());
                                set_run_error.set(String::new());
                            }
                            Err(_) => {
                                set_run_error.set(String::from("no tool is waiting"));
                            }
                        }
                    });
                }>"Deny"</button>
            </section>
            <section id="profile-editor">
                <h1>{screen.editor_label}</h1>
                <p>{screen.editor_help}</p>
                <label for="name">{screen.controls[0].label}</label>
                <input id="name" type="text" prop:value=name/>
                <p>{screen.controls[0].help}</p>
                <label for="model">{screen.controls[1].label}</label>
                <input id="model" type="text" prop:value=model/>
                <p>{screen.controls[1].help}</p>
                <label for="tools">{screen.controls[2].label}</label>
                <input id="tools" type="text" prop:value=move || tools.get() on:input=move |ev| set_tools.set(event_target_value(&ev))/>
                <p>{screen.controls[2].help}</p>
                <label for="memory">{screen.controls[3].label}</label>
                <select id="memory" prop:value=move || memory_mode_value.get() on:change=move |ev| set_memory_mode_value.set(event_target_value(&ev))>
                    <option value="none">"None"</option>
                    <option value="session">"Session"</option>
                    <option value="long-term">"Long-term"</option>
                </select>
                <p>{screen.controls[3].help}</p>
                <button id="save-memory" on:click=move |_| {
                    let id = profile_name.get();
                    let mode = memory_mode_value.get();
                    spawn_local(async move {
                        match set_memory_mode(&id, &mode).await {
                            Ok(_) => set_run_error.set(String::new()),
                            Err(err) => {
                                let raw = err.as_string().unwrap_or_default();
                                if raw.contains("the memory mode is not allowed") {
                                    set_run_error.set(String::from("The memory mode is not allowed."));
                                } else if raw.contains("the profile was not found") {
                                    set_run_error.set(String::from("The profile was not found."));
                                } else {
                                    set_run_error.set(String::from("The memory mode was not saved."));
                                }
                            }
                        }
                    });
                }>"Save memory"</button>
                <p id="share-state">{move || share_state.get()}</p>
                <label for="share-receiver">"Share with"</label>
                <input id="share-receiver" type="text" prop:value=move || share_receiver.get() on:input=move |ev| set_share_receiver.set(event_target_value(&ev))/>
                <label for="share-scope">"Share scope"</label>
                <input id="share-scope" type="text" prop:value=move || share_scope.get() on:input=move |ev| set_share_scope.set(event_target_value(&ev))/>
                <label for="share-confirm">"Confirm share"</label>
                <input id="share-confirm" type="checkbox" prop:checked=move || share_confirm.get() on:change=move |ev| set_share_confirm.set(event_target_checked(&ev))/>
                <p>"This shares one memory scope with another profile after you confirm."</p>
                <button id="start-share" on:click=move |_| {
                    let id = profile_name.get();
                    let receiver = share_receiver.get();
                    let scope = share_scope.get();
                    let confirm = if share_confirm.get() { "yes" } else { "no" };
                    spawn_local(async move {
                        match bind::start_share(&id, &receiver, &scope, confirm).await {
                            Ok(_) => {
                                set_run_error.set(String::new());
                                set_share_state.set(load_share_state(&id).await);
                            }
                            Err(err) => set_run_error.set(share_error_text(&err)),
                        }
                    });
                }>"Share memory"</button>
                <button id="stop-share" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match bind::turn_off_share(&id).await {
                            Ok(_) => {
                                set_run_error.set(String::new());
                                set_share_state.set(load_share_state(&id).await);
                            }
                            Err(err) => set_run_error.set(share_error_text(&err)),
                        }
                    });
                }>"Stop sharing"</button>
                <Show when=move || share_state.get() == "pending">
                    <button id="give-copy" on:click=move |_| choose_share_label("Give a copy", profile_name, set_share_state, set_run_error)>"Give a copy"</button>
                    <button id="end-copy" on:click=move |_| choose_share_label("End with no copy", profile_name, set_share_state, set_run_error)>"End with no copy"</button>
                    <button id="share-back" on:click=move |_| choose_share_label("Turn sharing back on", profile_name, set_share_state, set_run_error)>"Turn sharing back on"</button>
                    <button id="decide-later" on:click=move |_| choose_share_label("Decide later", profile_name, set_share_state, set_run_error)>"Decide later"</button>
                </Show>
                <p>"These notes stay with this profile until you delete them."</p>
                <button id="show-notes" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match bind::list_memory(&id).await {
                            Ok(value) => {
                                set_run_error.set(String::new());
                                set_memory_notes.set(value.as_string().unwrap_or_else(|| String::from("{\"notes\":[]}")));
                            }
                            Err(err) => set_run_error.set(memory_notes_error_text(&err)),
                        }
                    });
                }>"Show notes"</button>
                <p id="memory-notes">{move || memory_notes.get()}</p>
                <button id="export-notes" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match bind::export_memory(&id).await {
                            Ok(value) => {
                                set_run_error.set(String::new());
                                set_memory_export.set(value.as_string().unwrap_or_default());
                            }
                            Err(err) => set_run_error.set(memory_notes_error_text(&err)),
                        }
                    });
                }>"Export notes"</button>
                <p id="memory-export">{move || memory_export.get()}</p>
                <button id="delete-notes" on:click=move |_| {
                    let id = profile_name.get();
                    spawn_local(async move {
                        match bind::delete_memory(&id).await {
                            Ok(_) => {
                                set_run_error.set(String::new());
                                set_memory_notes.set(String::from("{\"notes\":[]}"));
                                set_memory_export.set(String::new());
                            }
                            Err(err) => set_run_error.set(memory_notes_error_text(&err)),
                        }
                    });
                }>"Delete notes"</button>
                <label for="stay">{screen.controls[4].label}</label>
                <input id="stay" type="checkbox" prop:checked=move || offline_only.get() on:change=move |ev| {
                    let checked = event_target_checked(&ev);
                    set_offline_only.set(checked);
                    set_hand_flag.set(Some(checked));
                }/>
                <p>{screen.controls[4].help}</p>
            </section>
            <p id="version">{version}</p>
        </main>
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
fn start_starter(
    template_id: String,
    set_saved: leptos::prelude::WriteSignal<Vec<loop_field::ListedProfile>>,
    set_profile_name: leptos::prelude::WriteSignal<String>,
    set_offline_only: leptos::prelude::WriteSignal<bool>,
    set_readiness: leptos::prelude::WriteSignal<String>,
    set_run_error: leptos::prelude::WriteSignal<String>,
    set_catalog_rows: leptos::prelude::WriteSignal<Vec<tools_panel::CatalogControl>>,
    set_policy_rows: leptos::prelude::WriteSignal<Vec<tools_panel::PolicyControl>>,
    set_saved_prompt: leptos::prelude::WriteSignal<String>,
    set_saved_persona: leptos::prelude::WriteSignal<String>,
    set_model_kind: leptos::prelude::WriteSignal<String>,
    set_model_name: leptos::prelude::WriteSignal<String>,
    set_loop_depth: leptos::prelude::WriteSignal<String>,
    set_endpoint_url: leptos::prelude::WriteSignal<String>,
    set_hosted_kind: leptos::prelude::WriteSignal<String>,
    set_hosted_name: leptos::prelude::WriteSignal<String>,
    set_hosted_key_name: leptos::prelude::WriteSignal<String>,
    set_tools: leptos::prelude::WriteSignal<String>,
) {
    use leptos::prelude::*;
    wasm_bindgen_futures::spawn_local(async move {
        match bind::start_from_template(&template_id).await {
            Ok(_) => {
                set_profile_name.set(template_id.clone());
                let rows = load_saved().await;
                apply_saved_offline(&template_id, &rows, set_offline_only, set_readiness);
                set_saved.set(rows);
                load_controls(
                    &template_id,
                    set_catalog_rows,
                    set_policy_rows,
                    set_saved_prompt,
                    set_saved_persona,
                    set_model_kind,
                    set_model_name,
                    set_loop_depth,
                    set_endpoint_url,
                    set_hosted_kind,
                    set_hosted_name,
                    set_hosted_key_name,
                    set_tools,
                    set_run_error,
                )
                .await;
                set_run_error.set(String::from("Add a model and save."));
            }
            Err(err) => {
                let raw = err.as_string().unwrap_or_default();
                if raw.contains("the starter is already saved") {
                    set_run_error.set(String::from("The starter is already saved."));
                } else {
                    set_run_error.set(String::from("The starter was not saved."));
                }
            }
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn load_starters() -> Vec<loop_field::ListedStarter> {
    let Ok(value) = bind::list_templates().await else {
        return Vec::new();
    };
    let Some(text) = value.as_string() else {
        return Vec::new();
    };
    loop_field::starters_from_list(&text)
}

#[cfg(target_arch = "wasm32")]
fn share_error_text(err: &wasm_bindgen::JsValue) -> String {
    let raw = err.as_string().unwrap_or_default();
    if raw.contains("sharing needs a confirm") {
        String::from("Sharing needs a confirm.")
    } else if raw.contains("a profile cannot share with itself") {
        String::from("A profile cannot share with itself.")
    } else if raw.contains("the profile was not found") {
        String::from("The profile was not found.")
    } else if raw.contains("the profile id is not allowed") {
        String::from("The profile id is not allowed.")
    } else if raw.contains("the scope name is not allowed") {
        String::from("The scope name is not allowed.")
    } else if raw.contains("sharing is already on") {
        String::from("Sharing is already on.")
    } else if raw.contains("sharing is not on") {
        String::from("Sharing is not on.")
    } else if raw.contains("the share choice is not allowed") {
        String::from("The share choice is not allowed.")
    } else {
        String::from("The share was not saved.")
    }
}

#[cfg(target_arch = "wasm32")]
fn memory_notes_error_text(err: &wasm_bindgen::JsValue) -> String {
    let raw = err.as_string().unwrap_or_default();
    if raw.contains("the profile was not found") {
        String::from("The profile was not found.")
    } else if raw.contains("the stored notes were not exported") {
        String::from("The stored notes were not exported.")
    } else if raw.contains("the stored notes were not deleted") {
        String::from("The stored notes were not deleted.")
    } else {
        String::from("The stored notes were not read.")
    }
}

#[cfg(target_arch = "wasm32")]
fn choose_share_label(
    choice: &'static str,
    profile_name: leptos::prelude::ReadSignal<String>,
    set_share_state: leptos::prelude::WriteSignal<String>,
    set_run_error: leptos::prelude::WriteSignal<String>,
) {
    use leptos::prelude::*;
    wasm_bindgen_futures::spawn_local(async move {
        let id = profile_name.get();
        match bind::choose_share(&id, choice).await {
            Ok(_) => {
                set_run_error.set(String::new());
                set_share_state.set(load_share_state(&id).await);
            }
            Err(err) => set_run_error.set(share_error_text(&err)),
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn load_share_state(id: &str) -> String {
    let Ok(value) = bind::share_status(id).await else {
        return String::from("none");
    };
    let Some(text) = value.as_string() else {
        return String::from("none");
    };
    if text.contains("\"state\":\"pending\"") {
        String::from("pending")
    } else if text.contains("\"state\":\"live\"") {
        String::from("live")
    } else {
        String::from("none")
    }
}

#[cfg(target_arch = "wasm32")]
async fn load_memory_mode(id: &str) -> String {
    let Ok(value) = bind::memory_mode(id).await else {
        return String::from("session");
    };
    let Some(text) = value.as_string() else {
        return String::from("session");
    };
    if text.is_empty() {
        String::from("session")
    } else {
        text
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
async fn load_controls(
    id: &str,
    set_catalog_rows: leptos::prelude::WriteSignal<Vec<tools_panel::CatalogControl>>,
    set_policy_rows: leptos::prelude::WriteSignal<Vec<tools_panel::PolicyControl>>,
    set_saved_prompt: leptos::prelude::WriteSignal<String>,
    set_saved_persona: leptos::prelude::WriteSignal<String>,
    set_model_kind: leptos::prelude::WriteSignal<String>,
    set_model_name: leptos::prelude::WriteSignal<String>,
    set_loop_depth: leptos::prelude::WriteSignal<String>,
    set_endpoint_url: leptos::prelude::WriteSignal<String>,
    set_hosted_kind: leptos::prelude::WriteSignal<String>,
    set_hosted_name: leptos::prelude::WriteSignal<String>,
    set_hosted_key_name: leptos::prelude::WriteSignal<String>,
    set_tools: leptos::prelude::WriteSignal<String>,
    set_run_error: leptos::prelude::WriteSignal<String>,
) -> bool {
    use leptos::prelude::Set;
    let mut failed = false;
    match bind::list_tool_catalog(id).await {
        Ok(value) => {
            if let Some(text) = value.as_string() {
                let rows = catalog_from_json(&text);
                set_tools.set(tools_panel::tools_text(&rows));
                set_catalog_rows.set(rows);
            } else {
                failed = true;
            }
        }
        Err(_) => failed = true,
    }
    match bind::list_policy_rules(id).await {
        Ok(value) => {
            if let Some(text) = value.as_string() {
                set_policy_rows.set(policy_from_json(&text));
            } else {
                failed = true;
            }
        }
        Err(_) => failed = true,
    }
    match bind::load_view(id).await {
        Ok(value) => {
            if let Some(text) = value.as_string() {
                let (prompt, persona) = persona_from_json(&text);
                set_saved_prompt.set(prompt);
                set_saved_persona.set(persona);
            } else {
                failed = true;
            }
        }
        Err(_) => failed = true,
    }
    match bind::read_model_picker(id).await {
        Ok(value) => {
            if let Some(text) = value.as_string() {
                let (kind, name, depth, endpoint) = picker_from_json(&text);
                if !kind.is_empty() {
                    set_model_kind.set(kind);
                }
                set_model_name.set(name);
                set_loop_depth.set(depth);
                set_endpoint_url.set(endpoint);
            } else {
                failed = true;
            }
        }
        Err(_) => failed = true,
    }
    match bind::read_hosted_picker(id).await {
        Ok(value) => {
            if let Some(text) = value.as_string() {
                let (kind, name, key_name) = hosted_from_json(&text);
                set_hosted_kind.set(kind);
                set_hosted_name.set(name);
                set_hosted_key_name.set(key_name);
            } else {
                failed = true;
            }
        }
        Err(_) => failed = true,
    }
    if failed {
        set_catalog_rows.set(Vec::new());
        set_policy_rows.set(Vec::new());
        set_saved_prompt.set(String::new());
        set_saved_persona.set(String::new());
        set_tools.set(String::new());
        let (kind, name, depth, endpoint) = cleared_picker_fields();
        set_model_kind.set(kind);
        set_model_name.set(name);
        set_loop_depth.set(depth);
        set_endpoint_url.set(endpoint);
        let hosted = hosted_panel::clear_hosted_fields();
        set_hosted_kind.set(hosted.kind);
        set_hosted_name.set(hosted.name);
        set_hosted_key_name.set(hosted.key_name);
        set_run_error.set(String::from(CONTROLS_READ_ERROR));
        true
    } else {
        set_run_error.set(String::new());
        false
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
const CONTROLS_READ_ERROR: &str = "The profile controls were not read.";

#[cfg(any(test, target_arch = "wasm32"))]
fn cleared_picker_fields() -> (String, String, String, String) {
    (String::new(), String::new(), String::new(), String::new())
}

#[cfg(any(test, target_arch = "wasm32"))]
fn error_after_reload(load_failed: bool, kept: &str, next: &str) -> String {
    if load_failed {
        kept.to_string()
    } else {
        next.to_string()
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn catalog_from_json(text: &str) -> Vec<tools_panel::CatalogControl> {
    json_objects(text)
        .into_iter()
        .filter_map(|object| {
            let name = json_string(&object, "name")?;
            let enabled = json_bool(&object, "enabled").unwrap_or(false);
            let permission = json_string(&object, "permission_text")
                .unwrap_or_else(|| tools_panel::STAYS_ON_THIS_COMPUTER.to_string());
            Some(tools_panel::CatalogControl {
                name,
                enabled,
                stays_on_this_computer: json_bool(&object, "stays_on_this_computer")
                    .unwrap_or(false),
                permission_text: permission,
                enable_label: "Enable",
                enable_help: "This adds the tool to the profile. Read the permission first.",
            })
        })
        .collect()
}

#[cfg(any(test, target_arch = "wasm32"))]
fn policy_from_json(text: &str) -> Vec<tools_panel::PolicyControl> {
    json_objects(text)
        .into_iter()
        .filter_map(|object| {
            let tool = json_string(&object, "tool")?;
            let stored = json_string(&object, "rule");
            let stored_rule = stored.as_deref().and_then(meldi_core::Rule::parse);
            Some(tools_panel::PolicyControl {
                tool,
                stored_rule,
                stored_text: stored.unwrap_or_default(),
                rule_label: "Rule",
                rule_help: "Choose allow, ask, or deny. An empty stored rule is not allow.",
            })
        })
        .collect()
}

#[cfg(any(test, target_arch = "wasm32"))]
fn persona_from_json(text: &str) -> (String, String) {
    (
        json_string(text, "prompt").unwrap_or_default(),
        json_string(text, "persona").unwrap_or_default(),
    )
}

#[cfg(any(test, target_arch = "wasm32"))]
fn picker_from_json(text: &str) -> (String, String, String, String) {
    let depth = json_number(text, "loop_depth").unwrap_or_default();
    (
        json_string(text, "kind").unwrap_or_default(),
        json_string(text, "name").unwrap_or_default(),
        depth,
        json_string(text, "endpoint_url").unwrap_or_default(),
    )
}

#[cfg(any(test, target_arch = "wasm32"))]
fn hosted_from_json(text: &str) -> (String, String, String) {
    (
        json_string(text, "kind").unwrap_or_default(),
        json_string(text, "name").unwrap_or_default(),
        json_string(text, "key_name").unwrap_or_default(),
    )
}

#[cfg(any(test, target_arch = "wasm32"))]
fn json_objects(text: &str) -> Vec<String> {
    let mut rows = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(end) = skip_json_value(text, i) {
                rows.push(text[i..end].to_string());
                i = end;
                continue;
            }
            break;
        }
        i += 1;
    }
    rows
}

#[cfg(any(test, target_arch = "wasm32"))]
fn json_string(text: &str, key: &str) -> Option<String> {
    match object_field(text, key)? {
        JsonField::String(value) => Some(value),
        JsonField::Null | JsonField::Other => None,
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn json_bool(text: &str, key: &str) -> Option<bool> {
    match object_field(text, key)? {
        JsonField::Other if field_raw(text, key)? == "true" => Some(true),
        JsonField::Other if field_raw(text, key)? == "false" => Some(false),
        _ => None,
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn json_number(text: &str, key: &str) -> Option<String> {
    let raw = field_raw(text, key)?;
    if raw == "null" {
        return None;
    }
    if raw.chars().all(|ch| ch.is_ascii_digit()) && !raw.is_empty() {
        Some(raw)
    } else {
        None
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
enum JsonField {
    String(String),
    Null,
    Other,
}

#[cfg(any(test, target_arch = "wasm32"))]
fn object_field(text: &str, key: &str) -> Option<JsonField> {
    let raw = field_raw(text, key)?;
    if raw == "null" {
        return Some(JsonField::Null);
    }
    if raw.starts_with('"') {
        return parse_json_string(&raw).map(|(value, _)| JsonField::String(value));
    }
    Some(JsonField::Other)
}

#[cfg(any(test, target_arch = "wasm32"))]
fn field_raw(text: &str, key: &str) -> Option<String> {
    let trimmed = text.trim();
    let inner = trimmed.strip_prefix('{')?.strip_suffix('}')?;
    let mut rest = inner.trim();
    while !rest.is_empty() {
        let (found, after_key) = parse_json_string(rest)?;
        rest = after_key.trim_start().strip_prefix(':')?.trim_start();
        let end = skip_json_value(rest, 0)?;
        if found == key {
            return Some(rest[..end].trim().to_string());
        }
        rest = rest[end..].trim_start();
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start();
        } else if rest.is_empty() {
            break;
        } else {
            return None;
        }
    }
    None
}

#[cfg(any(test, target_arch = "wasm32"))]
fn skip_json_value(text: &str, start: usize) -> Option<usize> {
    let rest = text.get(start..)?;
    let first = rest.chars().next()?;
    match first {
        '"' => parse_json_string(rest).map(|(_, tail)| text.len() - tail.len()),
        '{' | '[' => skip_json_nested(text, start),
        _ => {
            let end = rest
                .find(|ch: char| ch == ',' || ch == '}' || ch == ']' || ch.is_whitespace())
                .unwrap_or(rest.len());
            Some(start + end)
        }
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn skip_json_nested(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let open = bytes[start];
    let close = if open == b'{' { b'}' } else { b']' };
    let mut i = start + 1;
    let mut depth = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let (_, tail) = parse_json_string(&text[i..])?;
                i = text.len() - tail.len();
            }
            b if b == open => {
                depth += 1;
                i += 1;
            }
            b if b == close => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}

#[cfg(any(test, target_arch = "wasm32"))]
fn parse_json_string(text: &str) -> Option<(String, &str)> {
    let rest = text.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '"' => return Some((out, &rest[index + 1..])),
            '\\' => {
                let (_, next) = chars.next()?;
                match next {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => out.push(parse_json_unicode(&mut chars)?),
                    _ => return None,
                }
            }
            other if other.is_control() => return None,
            other => out.push(other),
        }
    }
    None
}

#[cfg(any(test, target_arch = "wasm32"))]
fn parse_json_unicode(chars: &mut std::str::CharIndices<'_>) -> Option<char> {
    let unit = hex4(chars)?;
    if (0xDC00..=0xDFFF).contains(&unit) {
        return None;
    }
    if (0xD800..=0xDBFF).contains(&unit) {
        let (_, slash) = chars.next()?;
        let (_, u) = chars.next()?;
        if slash != '\\' || u != 'u' {
            return None;
        }
        let low = hex4(chars)?;
        if !(0xDC00..=0xDFFF).contains(&low) {
            return None;
        }
        let code = 0x10000 + (((u32::from(unit) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
        char::from_u32(code)
    } else {
        char::from_u32(u32::from(unit))
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn hex4(chars: &mut std::str::CharIndices<'_>) -> Option<u16> {
    let mut value = 0u16;
    for _ in 0..4 {
        let (_, ch) = chars.next()?;
        value = value.checked_mul(16)? + u16::try_from(ch.to_digit(16)?).ok()?;
    }
    Some(value)
}

#[cfg(target_arch = "wasm32")]
async fn load_saved() -> Vec<loop_field::ListedProfile> {
    use bind::list_profiles;
    let Ok(value) = list_profiles().await else {
        return Vec::new();
    };
    let Some(text) = value.as_string() else {
        return Vec::new();
    };
    loop_field::rows_from_list(&text)
}

#[cfg(target_arch = "wasm32")]
fn apply_saved_offline(
    id: &str,
    rows: &[loop_field::ListedProfile],
    set_offline_only: leptos::prelude::WriteSignal<bool>,
    set_readiness: leptos::prelude::WriteSignal<String>,
) {
    use leptos::prelude::Set;
    if let Some(row) = rows.iter().find(|row| row.id == id) {
        set_offline_only.set(row.offline_only);
        set_readiness.set(loop_field::readiness_text(&row.needs_network));
    }
}

/// Read-only fixture for the screen helper. The saved list comes from the shell.
/// The shell saves through the profile store.
struct PageProfiles;

impl meldi_core::UiPort for PageProfiles {
    fn profiles(&self) -> Vec<meldi_core::ProfileSummary> {
        vec![meldi_core::ProfileSummary {
            id: "home".to_string(),
            name: "Home".to_string(),
            model: None,
            version: 0,
            offline_only: false,
            needs_network: Vec::new(),
        }]
    }

    fn editor(&self) -> Option<meldi_core::ProfileEditor> {
        Some(meldi_core::ProfileEditor {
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

fn fixture_profile() -> meldi_core::Profile {
    let model = meldi_core::ModelRef::new(meldi_core::LocalKind::Ollama, "local").expect("model");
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    #[test]
    fn page_keys_match_the_tauri_command_arguments() {
        let bind = include_str!("bind.rs");
        let shell = include_str!("../../meldi-shell/src/main.rs");
        assert!(shell.contains("template_id: String"));
        assert!(shell.contains("model_name: String"));
        assert!(shell.contains("loop_depth: String"));
        assert!(!shell.contains("rename_all"));
        for key in [
            "templateId",
            "modelName",
            "loopDepth",
            "id",
            "name",
            "kind",
            "tools",
            "bundle",
            "moduleId",
            "version",
            "fromId",
            "toId",
            "fromVersion",
            "toVersion",
            "saveChoice",
            "copyId",
            "offlineOnly",
            "endpointUrl",
            "mode",
            "receiverId",
            "scope",
            "confirm",
            "choice",
        ] {
            assert!(bind.contains(&format!("\"{key}\"")), "{key}");
        }
        assert!(!bind.contains("\"template_id\""));
        assert!(!bind.contains("\"model_name\""));
        assert!(!bind.contains("\"loop_depth\""));
        let page = include_str!("main.rs");
        assert!(page.contains("Add a model and save."));
        assert!(page.contains("The starter is already saved."));
        assert!(page.contains("set_profile_name.set(template_id)"));
        assert!(page.contains("Keep mine"));
        assert!(page.contains("Keep theirs"));
        assert!(page.contains("Save as copy"));
        assert!(page.contains("An outside edit stops this save."));
        assert!(page.contains("None"));
        assert!(page.contains("Session"));
        assert!(page.contains("Long-term"));
        assert!(page.contains("This chooses what the profile remembers."));
        assert!(page.contains("Share memory"));
        assert!(page.contains("Confirm share"));
        assert!(page.contains("Stop sharing"));
        assert!(
            page.contains("This shares one memory scope with another profile after you confirm.")
        );
        assert!(page.contains("Give a copy"));
        assert!(page.contains("End with no copy"));
        assert!(page.contains("Turn sharing back on"));
        assert!(page.contains("Decide later"));
        assert!(page.contains("Show notes"));
        assert!(page.contains("Export notes"));
        assert!(page.contains("Delete notes"));
        assert!(page.contains("These notes stay with this profile until you delete them."));
        assert!(page.contains("Stay on this computer"));
        assert!(page.contains("This blocks network access by the modules in this profile."));
        assert!(page.contains("Network needs"));
        assert!(page.contains("offline-readiness"));
        assert!(page.contains("offline_view_for_name"));
        assert!(page.contains("clear_hand_flag"));
        assert!(page.contains("unsaved_readiness"));
        assert!(page.contains("Offline only stayed on."));
        assert!(page.contains("apply_saved_offline(&id, &rows, set_offline_only, set_readiness)"));
        assert!(page.contains("apply_saved_offline(&from, &rows, set_offline_only, set_readiness)"));
        assert!(page.contains("A profile cannot share with itself."));
        assert!(page.contains("The profile lock is not allowed."));
        assert!(page.contains("the profile lock is not allowed"));
    }

    #[test]
    fn bind_uses_the_public_invoke() {
        let source = include_str!("bind.rs");
        assert!(source.contains("__TAURI__"));
        assert!(source.contains("core"));
        assert!(source.contains("invoke"));
        assert!(source.contains("app_version"));
        assert!(source.contains("list_profiles"));
        assert!(source.contains("list_templates"));
        assert!(source.contains("start_from_template"));
        assert!(source.contains("export_profile"));
        assert!(source.contains("import_profile"));
        assert!(source.contains("pin_module"));
        assert!(source.contains("list_versions"));
        assert!(source.contains("diff_versions"));
        assert!(source.contains("rollback_profile"));
        assert!(source.contains("copy_profile"));
        assert!(source.contains("memory_mode"));
        assert!(source.contains("set_memory_mode"));
        assert!(source.contains("share_status"));
        assert!(source.contains("start_share"));
        assert!(source.contains("turn_off_share"));
        assert!(source.contains("choose_share"));
        assert!(source.contains("list_memory"));
        assert!(source.contains("export_memory"));
        assert!(source.contains("delete_memory"));
        assert!(source.contains("list_tool_catalog"));
        assert!(source.contains("list_policy_rules"));
        assert!(source.contains("save_tool_enabled"));
        assert!(source.contains("save_policy_rule"));
        assert!(source.contains("load_view"));
        assert!(source.contains("save_persona"));
        assert!(source.contains("read_model_picker"));
        assert!(source.contains("save_model_picker"));
        assert!(source.contains("read_hosted_picker"));
        assert!(source.contains("save_hosted_picker"));
        assert!(source.contains("\"keyName\""));
        assert!(!source.contains("\"key_name\""));
        assert!(source.contains("\"endpointUrl\""));
        assert!(!source.contains("\"endpoint_url\""));
        assert!(!source.contains("\"loop_depth\""));
        assert!(source.contains("\"id\""));
        assert!(source.contains("\"mode\""));
        assert!(source.contains("\"receiverId\""));
        assert!(source.contains("\"scope\""));
        assert!(source.contains("\"confirm\""));
        assert!(source.contains("\"choice\""));
        assert!(!source.contains("receiver_id"));
        assert!(!source.contains("memoryMode"));
        assert!(source.contains("\"fromId\""));
        assert!(source.contains("\"toId\""));
        assert!(source.contains("\"fromVersion\""));
        assert!(source.contains("\"toVersion\""));
        assert!(source.contains("\"bundle\""));
        assert!(source.contains("\"moduleId\""));
        assert!(source.contains("save_profile"));
        assert!(source.contains("\"modelName\""));
        assert!(source.contains("\"loopDepth\""));
        assert!(source.contains("\"saveChoice\""));
        assert!(source.contains("\"copyId\""));
        assert!(source.contains("\"offlineOnly\""));
        assert!(!source.contains("\"save_choice\""));
        assert!(!source.contains("\"copy_id\""));
        assert!(source.contains("\"templateId\""));
        assert!(!source.contains("\"model_name\""));
        assert!(!source.contains("\"loop_depth\""));
        assert!(!source.contains("\"template_id\""));
        assert!(source.contains("run_profile"));
        assert!(source.contains("deny_profile"));
        assert!(source.contains("resume_profile"));
        assert!(!source.contains("listen-token"));
        assert!(!source.contains("local-model"));
        assert!(!source.contains("sha384"));
        let needle = format!("{}{}", "__TAURI", "_INTERNALS__");
        assert!(!source.contains(&needle));
        assert!(!source.contains("fetch("));
    }

    #[test]
    fn product_source_does_not_call_the_internal_api() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut offenders = Vec::new();
        let needle = format!("{}{}", "__TAURI", "_INTERNALS__");
        walk(&root, &needle, &mut offenders);
        assert!(
            offenders.is_empty(),
            "product source calls the internal Tauri name: {offenders:?}"
        );
    }

    fn walk(dir: &Path, needle: &str, offenders: &mut Vec<String>) {
        let entries =
            fs::read_dir(dir).unwrap_or_else(|err| panic!("read {}: {err}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|err| panic!("dir entry: {err}"));
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "target" || name == "node_modules" || name == "dist" || name == "gen" {
                continue;
            }
            if path.is_dir() {
                walk(&path, needle, offenders);
                continue;
            }
            let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
                continue;
            };
            if !matches!(
                ext,
                "rs" | "js" | "html" | "toml" | "json" | "yml" | "yaml" | "sh"
            ) {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_default();
            if text.contains(needle) {
                offenders.push(path.display().to_string());
            }
        }
    }

    #[test]
    fn the_page_crate_does_not_pull_the_model_client_or_the_file_store() {
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("meldi-core"));
        let lock = include_str!("../../Cargo.lock");
        let reached = resolved_names(lock, "meldi-ui");
        assert!(reached.iter().any(|name| name == "meldi-core"));
        for banned in [
            "meldi-local",
            "meldi-store",
            "meldi-sandbox",
            "meldi-math",
            "ureq",
            "rusqlite",
            "rustls",
            "aws-lc-rs",
        ] {
            assert!(
                !reached.iter().any(|name| name == banned),
                "{banned} is in the page graph"
            );
        }
        let source = include_str!("screen.rs");
        assert!(source.contains("UiPort"));
        assert!(!source.contains("LocalClient"));
        assert!(!source.contains("MemoryStore"));
    }

    fn resolved_names(lock: &str, root: &str) -> Vec<String> {
        let mut packages = Vec::new();
        for block in lock.split("[[package]]").skip(1) {
            let mut name = String::new();
            let mut version = String::new();
            let mut deps = Vec::new();
            let mut in_deps = false;
            for line in block.lines() {
                if let Some(rest) = line.strip_prefix("name = \"") {
                    name = rest.trim_end_matches('"').to_string();
                } else if let Some(rest) = line.strip_prefix("version = \"") {
                    version = rest.trim_end_matches('"').to_string();
                }
                if line.starts_with("dependencies = [") {
                    in_deps = true;
                    continue;
                }
                if in_deps {
                    if line.starts_with(']') {
                        in_deps = false;
                        continue;
                    }
                    let trimmed = line.trim().trim_end_matches(',').trim_matches('"');
                    let mut parts = trimmed.split_whitespace();
                    let dep_name = parts.next().unwrap_or("");
                    let dep_version = parts.next().unwrap_or("");
                    if !dep_name.is_empty() {
                        deps.push((dep_name.to_string(), dep_version.to_string()));
                    }
                }
            }
            if !name.is_empty() {
                packages.push((name, version, deps));
            }
        }
        let Some((_, root_version, _)) = packages.iter().find(|(name, _, _)| name == root) else {
            return Vec::new();
        };
        let mut seen = Vec::new();
        let mut names = Vec::new();
        let mut queue = vec![(root.to_string(), root_version.clone())];
        while let Some((name, version)) = queue.pop() {
            if seen
                .iter()
                .any(|(have_name, have_version)| have_name == &name && have_version == &version)
            {
                continue;
            }
            seen.push((name.clone(), version.clone()));
            names.push(name.clone());
            for (_, pkg_version, deps) in packages
                .iter()
                .filter(|(pkg_name, pkg_version, _)| pkg_name == &name && pkg_version == &version)
            {
                let _ = pkg_version;
                for (dep_name, dep_version) in deps {
                    if dep_version.is_empty() {
                        for (item_name, item_version, _) in
                            packages.iter().filter(|(pkg, _, _)| pkg == dep_name)
                        {
                            queue.push((item_name.clone(), item_version.clone()));
                        }
                    } else {
                        queue.push((dep_name.clone(), dep_version.clone()));
                    }
                }
            }
        }
        names
    }

    #[test]
    fn page_crate_has_no_network_client() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("reqwest"));
    }

    #[test]
    fn index_imports_the_wasm_bindgen_output_name() {
        let html = include_str!("../index.html");
        assert!(html.contains("src=\"./meldi-ui.js\""));
        assert!(!html.contains("meldi_ui.js"));
        assert!(!html.contains("type=\"module\""));
    }

    #[test]
    fn json_decoder_keeps_prompt_text_from_spoofing_persona() {
        let crafted = r#"{"prompt":"safe\u0022,\"persona\":\"spoofed","persona":"real"}"#;
        let (prompt, persona) = crate::persona_from_json(crafted);
        assert_eq!(prompt, "safe\",\"persona\":\"spoofed");
        assert_eq!(persona, "real");
        let escaped = r#"{"prompt":"a\b\f\u0041","persona":"b"}"#;
        let (prompt, persona) = crate::persona_from_json(escaped);
        assert_eq!(prompt, "a\u{0008}\u{000c}A");
        assert_eq!(persona, "b");
        let rows = crate::json_objects(
            r#"[{"name":"read_note","permission_text":"has } brace","enabled":true}]"#,
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(
            crate::json_string(&rows[0], "name").as_deref(),
            Some("read_note")
        );
        assert_eq!(crate::json_bool(&rows[0], "enabled"), Some(true));
        let catalog = crate::catalog_from_json(
            r#"[{"name":"read_note","enabled":true,"stays_on_this_computer":true,"permission_text":"This tool stays on this computer."}]"#,
        );
        assert_eq!(catalog.len(), 1);
        assert!(catalog[0].enabled);
        let policy =
            crate::policy_from_json(r#"[{"tool":"read_note","rule":null,"effective":"ask"}]"#);
        assert_eq!(policy.len(), 1);
        assert_eq!(policy[0].tool, "read_note");
        let picker = crate::picker_from_json(
            r#"{"kind":"ollama","name":"llama3","loop_depth":null,"endpoint_url":"http://127.0.0.1:11434/"}"#,
        );
        assert_eq!(picker.0, "ollama");
        assert_eq!(picker.2, "");
        assert_eq!(
            crate::json_number(r#"{"loop_depth":2}"#, "loop_depth").as_deref(),
            Some("2")
        );
        let hosted = crate::hosted_from_json(
            r#"{"kind":"openai","name":"gpt-test","key_name":"openai/home","ready":true}"#,
        );
        assert_eq!(hosted.0, "openai");
        assert_eq!(hosted.1, "gpt-test");
        assert_eq!(hosted.2, "openai/home");
        assert!(!hosted.2.contains("api_key"));
    }

    #[test]
    fn load_controls_fail_clears_the_model_picker_fields() {
        let (kind, name, depth, endpoint) = crate::cleared_picker_fields();
        assert!(kind.is_empty());
        assert!(name.is_empty());
        assert!(depth.is_empty());
        assert!(endpoint.is_empty());
        let hosted = crate::hosted_panel::clear_hosted_fields();
        assert!(hosted.kind.is_empty());
        assert!(hosted.name.is_empty());
        assert!(hosted.key_name.is_empty());
    }

    #[test]
    fn rollback_tool_and_policy_keep_the_load_error() {
        let kept = crate::CONTROLS_READ_ERROR;
        assert_eq!(
            crate::error_after_reload(true, kept, "Offline only stayed on."),
            kept
        );
        assert_eq!(crate::error_after_reload(true, kept, ""), kept);
        assert_eq!(
            crate::error_after_reload(false, kept, "Offline only stayed on."),
            "Offline only stayed on."
        );
        assert_eq!(crate::error_after_reload(false, kept, ""), "");
        let source = include_str!("main.rs");
        assert!(source.contains("error_after_reload"));
        assert!(source.contains("cleared_picker_fields"));
        assert!(source.contains("save_hosted_picker"));
        let hosted_save = source
            .split("id=\"save-hosted-model\"")
            .nth(1)
            .expect("hosted save");
        assert!(hosted_save.contains("cleared_picker_fields"));
    }
}
