// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

#[cfg(any(test, feature = "shell"))]
mod demo;
mod hosted_cmd;
mod model_cmd;
mod persona_cmd;
mod tools_cmd;

#[cfg_attr(feature = "shell", tauri::command)]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn main() {
    let staging = match meldi_store::staging_dir() {
        Ok(staging) => staging,
        Err(err) => fail_startup(&err),
    };
    if let Err(err) = meldi_store::init_staging(&staging) {
        fail_startup(&err);
    }
    composition_root();
    #[cfg(feature = "shell")]
    run_shell();
    #[cfg(not(feature = "shell"))]
    {
        println!("{}", app_version());
    }
}

/// Composition root. The shell builds the adapters. The page does not.
/// Startup names the constructors. It does not open a model socket.
/// It does not open memory files. A later slice calls them for a run.
fn composition_root() {
    let _model = model_client as fn() -> meldi_local::LocalClient;
    let _memory = memory_store
        as fn(&std::path::Path) -> Result<meldi_core::MemoryStore, meldi_core::MemoryError>;
    let _share = share_store as fn(&std::path::Path, &[u8]) -> std::io::Result<()>;
    let _stage =
        meldi_store::init_staging as fn(&std::path::Path) -> Result<(), meldi_core::StageError>;
    let _catalog =
        tools_cmd::list_tool_catalog as fn(&std::path::Path, &str) -> Result<String, String>;
    let _policy =
        tools_cmd::list_policy_rules as fn(&std::path::Path, &str) -> Result<String, String>;
    let _enable = tools_cmd::save_tool_enabled
        as fn(&std::path::Path, &str, &str, bool) -> Result<(), String>;
    let _rule =
        tools_cmd::save_policy_rule as fn(&std::path::Path, &str, &str, &str) -> Result<(), String>;
    let _persona = persona_cmd::load_view
        as fn(&std::path::Path, &str) -> Result<meldi_core::PersonaView, String>;
    let _save_persona =
        persona_cmd::save_persona as fn(&std::path::Path, &str, &str, &str) -> Result<(), String>;
    let _picker = model_cmd::read_model_picker
        as fn(&std::path::Path, &str) -> Result<meldi_core::ModelPickerView, String>;
    let _save_picker = model_cmd::save_model_picker
        as fn(&std::path::Path, &str, &str, &str, &str, &str) -> Result<(), String>;
    let _hosted_read = hosted_cmd::read_hosted_picker
        as fn(&std::path::Path, &str) -> Result<hosted_cmd::HostedPickerView, String>;
    let _hosted_save = hosted_cmd::save_hosted_picker
        as fn(&std::path::Path, &str, &str, &str, &str) -> Result<(), String>;
    let _keystore = keystore as fn() -> meldi_keystore::OsKeystore;
    let _hosted = hosted_client as fn() -> meldi_local::HostedClient;
    let _podman = podman_adapter as fn() -> meldi_sandbox::PodmanAdapter;
    let _docker = docker_adapter as fn() -> meldi_sandbox::DockerAdapter;
    let _hosted_ready = hosted_cmd::hosted_commands_ready as fn() -> bool;
    let _hosted_json = hosted_cmd::hosted_view_json as fn(&hosted_cmd::HostedPickerView) -> String;
    let _save_command = persona_cmd::SAVE_COMMAND;
}

fn model_client() -> meldi_local::LocalClient {
    meldi_local::LocalClient::new()
}

fn keystore() -> meldi_keystore::OsKeystore {
    meldi_keystore::OsKeystore
}

fn hosted_client() -> meldi_local::HostedClient {
    meldi_local::HostedClient::new().with_store(Box::new(meldi_keystore::OsKeystore))
}

fn podman_adapter() -> meldi_sandbox::PodmanAdapter {
    meldi_sandbox::PodmanAdapter
}

fn docker_adapter() -> meldi_sandbox::DockerAdapter {
    meldi_sandbox::DockerAdapter
}

fn memory_store(
    root: &std::path::Path,
) -> Result<meldi_core::MemoryStore, meldi_core::MemoryError> {
    meldi_store::open(root)
}

fn share_store(root: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    meldi_store::save_share_state(root, bytes)
}

fn fail_startup(err: &meldi_core::StageError) -> ! {
    eprintln!("meldi: {err}");
    std::process::exit(1);
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_profiles(state: tauri::State<'_, demo::Demo>) -> Result<String, String> {
    demo::list_profiles(state.owner_dir())
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_templates() -> String {
    demo::list_templates()
}

#[cfg(feature = "shell")]
#[tauri::command]
fn start_from_template(
    state: tauri::State<'_, demo::Demo>,
    template_id: String,
) -> Result<(), String> {
    demo::start_from_template(state.owner_dir(), &template_id)
}

#[cfg(feature = "shell")]
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn save_profile(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    name: String,
    kind: String,
    model_name: String,
    loop_depth: String,
    tools: String,
    save_choice: String,
    copy_id: String,
    offline_only: String,
) -> Result<(), String> {
    let depth = meldi_core::LoopDepth::parse_field(&loop_depth).map_err(|err| err.to_string())?;
    let offline = parse_offline_only(&offline_only)?;
    if save_choice.is_empty() {
        demo::save_profile_flag(
            state.owner_dir(),
            &id,
            &name,
            &kind,
            &model_name,
            depth,
            &tools,
            offline,
        )
    } else {
        demo::save_profile_choice(
            state.owner_dir(),
            demo::PageSave {
                id: &id,
                name: &name,
                kind: &kind,
                model_name: &model_name,
                loop_depth: depth,
                tools: &tools,
                save_choice: &save_choice,
                copy_id: &copy_id,
                offline_only: offline,
            },
        )
    }
}

#[cfg(feature = "shell")]
fn parse_offline_only(text: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" | "" => Ok(false),
        _ => Err("the offline setting is not allowed".to_string()),
    }
}

#[cfg(feature = "shell")]
#[tauri::command]
fn run_profile(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    prompt: String,
) -> Result<String, String> {
    let run = demo::run_profile(state.owner_dir(), &id, &prompt)?;
    Ok(run_view(&run))
}

#[cfg(feature = "shell")]
fn run_view(run: &demo::ProfileRun) -> String {
    if let (Some(tool), Some(input)) = (&run.pause_tool, &run.pause_input) {
        meldi_core::encode_pause_view(tool, input)
    } else {
        meldi_core::encode_run_view(&run.text, run.loop_status.as_str())
    }
}

#[cfg(feature = "shell")]
#[tauri::command]
fn resume_profile(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    let run = demo::resume_profile(state.owner_dir(), &id)?;
    Ok(run_view(&run))
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_tool_catalog(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    tools_cmd::list_tool_catalog(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_policy_rules(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    tools_cmd::list_policy_rules(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn save_tool_enabled(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    name: String,
    enabled: String,
) -> Result<(), String> {
    let on = parse_enabled(&enabled)?;
    tools_cmd::save_tool_enabled(state.owner_dir(), &id, &name, on)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn save_policy_rule(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    tool: String,
    rule: String,
) -> Result<(), String> {
    tools_cmd::save_policy_rule(state.owner_dir(), &id, &tool, &rule)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn load_view(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    let view = persona_cmd::load_view(state.owner_dir(), &id)?;
    Ok(encode_persona(&view))
}

#[cfg(feature = "shell")]
#[tauri::command]
fn save_persona(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    prompt: String,
    persona: String,
) -> Result<(), String> {
    persona_cmd::save_persona(state.owner_dir(), &id, &prompt, &persona)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn read_model_picker(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    let view = model_cmd::read_model_picker(state.owner_dir(), &id)?;
    Ok(encode_picker(&view))
}

#[cfg(feature = "shell")]
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn save_model_picker(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    kind: String,
    name: String,
    loop_depth: String,
    endpoint_url: String,
) -> Result<(), String> {
    model_cmd::save_model_picker(
        state.owner_dir(),
        &id,
        &kind,
        &name,
        &loop_depth,
        &endpoint_url,
    )
}

#[cfg(feature = "shell")]
#[tauri::command]
fn read_hosted_picker(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    let view = hosted_cmd::read_hosted_picker(state.owner_dir(), &id)?;
    Ok(hosted_cmd::hosted_view_json(&view))
}

#[cfg(feature = "shell")]
#[tauri::command]
fn save_hosted_picker(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    kind: String,
    name: String,
    key_name: String,
) -> Result<(), String> {
    hosted_cmd::save_hosted_picker(state.owner_dir(), &id, &kind, &name, &key_name)
}

#[cfg(feature = "shell")]
fn parse_enabled(text: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("the tool setting is not allowed".to_string()),
    }
}

#[cfg(feature = "shell")]
fn encode_persona(view: &meldi_core::PersonaView) -> String {
    let mut out = String::from("{\"prompt\":");
    push_json(&mut out, &view.prompt);
    out.push_str(",\"persona\":");
    push_json(&mut out, &view.persona);
    out.push('}');
    out
}

#[cfg(feature = "shell")]
fn encode_picker(view: &meldi_core::ModelPickerView) -> String {
    let mut out = String::from("{\"kind\":");
    push_json(&mut out, &view.kind);
    out.push_str(",\"name\":");
    push_json(&mut out, &view.name);
    out.push_str(",\"loop_depth\":");
    match view.loop_depth {
        Some(depth) => out.push_str(&depth.to_string()),
        None => out.push_str("null"),
    }
    out.push_str(",\"endpoint_url\":");
    push_json(&mut out, &view.endpoint_url);
    out.push('}');
    out
}

#[cfg(feature = "shell")]
fn push_json(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(feature = "shell")]
#[tauri::command]
fn deny_profile(state: tauri::State<'_, demo::Demo>, id: String) -> Result<(), String> {
    demo::deny_profile(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn export_profile(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::export_saved_profile(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn import_profile(state: tauri::State<'_, demo::Demo>, bundle: String) -> Result<(), String> {
    demo::import_saved_profile(state.owner_dir(), &bundle)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn pin_module(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    module_id: String,
    version: String,
) -> Result<(), String> {
    demo::pin_saved_module(state.owner_dir(), &id, &module_id, &version)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_versions(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::list_versions(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn diff_versions(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    from_version: String,
    to_version: String,
) -> Result<String, String> {
    demo::diff_versions(state.owner_dir(), &id, &from_version, &to_version)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn rollback_profile(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    version: String,
) -> Result<bool, String> {
    demo::rollback_profile(state.owner_dir(), &id, &version)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn copy_profile(
    state: tauri::State<'_, demo::Demo>,
    from_id: String,
    to_id: String,
) -> Result<(), String> {
    demo::copy_profile(state.owner_dir(), &from_id, &to_id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn memory_mode(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::memory_mode(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn set_memory_mode(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    mode: String,
) -> Result<(), String> {
    demo::set_memory_mode(state.owner_dir(), &id, &mode)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn share_status(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::share_status(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn start_share(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    receiver_id: String,
    scope: String,
    confirm: String,
) -> Result<(), String> {
    demo::start_share(state.owner_dir(), &id, &receiver_id, &scope, &confirm)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn turn_off_share(state: tauri::State<'_, demo::Demo>, id: String) -> Result<(), String> {
    demo::turn_off_share(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn choose_share(
    state: tauri::State<'_, demo::Demo>,
    id: String,
    choice: String,
) -> Result<(), String> {
    demo::choose_share(state.owner_dir(), &id, &choice)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn list_memory(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::list_memory(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn export_memory(state: tauri::State<'_, demo::Demo>, id: String) -> Result<String, String> {
    demo::export_memory(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
#[tauri::command]
fn delete_memory(state: tauri::State<'_, demo::Demo>, id: String) -> Result<(), String> {
    demo::delete_memory(state.owner_dir(), &id)
}

#[cfg(feature = "shell")]
fn run_shell() {
    use tauri::Manager;

    let dir = match meldi_core::owner_data_dir() {
        Ok(dir) => dir,
        Err(_) => {
            eprintln!("meldi: the data directory was not found");
            std::process::exit(1);
        }
    };
    let demo = match demo::Demo::start_at(&dir) {
        Ok(demo) => demo,
        Err(err) => {
            eprintln!("meldi: {err}");
            std::process::exit(1);
        }
    };
    let app = tauri::Builder::default()
        .manage(demo)
        .invoke_handler(tauri::generate_handler![
            app_version,
            list_profiles,
            list_templates,
            start_from_template,
            save_profile,
            run_profile,
            resume_profile,
            deny_profile,
            export_profile,
            import_profile,
            pin_module,
            list_versions,
            diff_versions,
            rollback_profile,
            copy_profile,
            memory_mode,
            set_memory_mode,
            share_status,
            start_share,
            turn_off_share,
            choose_share,
            list_memory,
            export_memory,
            delete_memory,
            list_tool_catalog,
            list_policy_rules,
            save_tool_enabled,
            save_policy_rule,
            load_view,
            save_persona,
            read_model_picker,
            save_model_picker,
            read_hosted_picker,
            save_hosted_picker
        ])
        .build(tauri::generate_context!())
        .expect("meldi-shell failed");
    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(demo) = app.try_state::<demo::Demo>() {
                demo.shutdown();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::app_version;

    #[test]
    fn the_shell_wires_the_adapters() {
        let _client = super::model_client();
        let _open = super::memory_store;
        let _share = super::share_store;
        let _stage = meldi_store::init_staging;
        let _keystore = super::keystore();
        let _hosted = super::hosted_client();
        let _podman = super::podman_adapter();
        let _docker = super::docker_adapter();
        super::composition_root();
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("meldi-local"));
        assert!(cargo.contains("meldi-store"));
        assert!(cargo.contains("meldi-keystore"));
        assert!(cargo.contains("meldi-sandbox"));
        let ui = include_str!("../../meldi-ui/Cargo.toml");
        assert!(!ui.contains("meldi-local"));
        assert!(!ui.contains("meldi-store"));
        assert!(!ui.contains("meldi-keystore"));
        assert!(!ui.contains("meldi-sandbox"));
        let core = include_str!("../../meldi-core/Cargo.toml");
        assert!(!core.contains("meldi-keystore"));
        assert!(!core.contains("meldi-sandbox"));
    }

    #[test]
    fn version_matches_the_package() {
        assert_eq!(app_version(), env!("CARGO_PKG_VERSION"));
    }

    #[cfg(unix)]
    #[test]
    fn sweep_error_stops_startup() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let scratch = std::env::temp_dir().join(format!("meldi-shell-start-{nanos}"));
        std::fs::create_dir(&scratch).expect("scratch");
        let real = scratch.join("real");
        std::fs::create_dir(&real).expect("real");
        let root = scratch.join("data");
        std::os::unix::fs::symlink(&real, &root).expect("link");
        let err = match meldi_store::init_staging(&root) {
            Err(err) => err,
            Ok(()) => panic!("symlink root"),
        };
        let line = format!("meldi: {err}");
        assert_eq!(line, "meldi: staging check failed");
        let shown = scratch.display().to_string();
        assert!(!line.contains(&shown));
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn capabilities_name_each_command() {
        let caps = include_str!("../capabilities/default.json");
        let build = include_str!("../build.rs");
        for name in [
            "allow-app-version",
            "allow-list-profiles",
            "allow-list-templates",
            "allow-start-from-template",
            "allow-save-profile",
            "allow-run-profile",
            "allow-resume-profile",
            "allow-deny-profile",
            "allow-export-profile",
            "allow-import-profile",
            "allow-pin-module",
            "allow-list-versions",
            "allow-diff-versions",
            "allow-rollback-profile",
            "allow-copy-profile",
            "allow-memory-mode",
            "allow-set-memory-mode",
            "allow-share-status",
            "allow-start-share",
            "allow-turn-off-share",
            "allow-choose-share",
            "allow-list-memory",
            "allow-export-memory",
            "allow-delete-memory",
        ] {
            assert!(caps.contains(name), "{name}");
        }
        assert!(build.contains("\"app_version\""));
        assert!(build.contains("\"list_profiles\""));
        assert!(build.contains("\"list_templates\""));
        assert!(build.contains("\"start_from_template\""));
        assert!(build.contains("\"save_profile\""));
        assert!(build.contains("\"run_profile\""));
        assert!(build.contains("\"resume_profile\""));
        assert!(build.contains("\"deny_profile\""));
        assert!(build.contains("\"export_profile\""));
        assert!(build.contains("\"import_profile\""));
        assert!(build.contains("\"pin_module\""));
        assert!(build.contains("\"list_versions\""));
        assert!(build.contains("\"diff_versions\""));
        assert!(build.contains("\"rollback_profile\""));
        assert!(build.contains("\"copy_profile\""));
        assert!(build.contains("\"memory_mode\""));
        assert!(build.contains("\"set_memory_mode\""));
        assert!(build.contains("\"share_status\""));
        assert!(build.contains("\"start_share\""));
        assert!(build.contains("\"turn_off_share\""));
        assert!(build.contains("\"choose_share\""));
        assert!(build.contains("\"list_memory\""));
        assert!(build.contains("\"export_memory\""));
        assert!(build.contains("\"delete_memory\""));
        assert!(build.contains("\"read_hosted_picker\""));
        assert!(build.contains("\"save_hosted_picker\""));
        assert!(!build.contains('*'));
        assert!(!build.contains("not_allowed"));
        assert!(!caps.contains("core:default"));
        assert!(!caps.contains("shell:"));
        assert!(!caps.contains("fs:"));
        assert!(!caps.contains("http:"));
        assert!(!caps.contains("not_allowed"));
    }

    #[test]
    fn product_handler_lists_the_demo_commands() {
        let source = include_str!("main.rs");
        let start = source.find("generate_handler!").expect("handler");
        let end = source[start..].find("])").expect("handler end") + start;
        let body = &source[start..end];
        assert!(body.contains("app_version"));
        assert!(body.contains("list_profiles"));
        assert!(body.contains("list_templates"));
        assert!(body.contains("start_from_template"));
        assert!(body.contains("save_profile"));
        assert!(body.contains("run_profile"));
        assert!(body.contains("resume_profile"));
        assert!(body.contains("deny_profile"));
        assert!(body.contains("export_profile"));
        assert!(body.contains("import_profile"));
        assert!(body.contains("share_status"));
        assert!(body.contains("start_share"));
        assert!(body.contains("turn_off_share"));
        assert!(body.contains("choose_share"));
        assert!(body.contains("read_hosted_picker"));
        assert!(body.contains("save_hosted_picker"));
        assert!(!body.contains("not_allowed"));
        let cargo = include_str!("../Cargo.toml");
        let shell = cargo
            .lines()
            .find(|line| line.contains("shell = ["))
            .expect("shell feature");
        assert!(!shell.contains("tauri/test"));
        assert!(!shell.contains("serde_json"));
    }

    #[test]
    fn csp_allows_only_local_assets() {
        let conf = include_str!("../tauri.conf.json");
        let csp = csp_value(conf);
        assert!(csp.contains("default-src 'self'"));
        assert!(csp.contains("connect-src ipc: http://ipc.localhost"));
        assert!(csp.contains("script-src 'self' 'wasm-unsafe-eval'"));
        assert!(!csp.contains("https:"));
        assert!(!csp.contains('*'));
        let mut http_urls = Vec::new();
        let mut rest = csp.as_str();
        while let Some(index) = rest.find("http://") {
            let start = index;
            let after = &rest[start..];
            let end = after.find([' ', ';']).unwrap_or(after.len());
            http_urls.push(&after[..end]);
            rest = &after[end..];
        }
        assert_eq!(http_urls, vec!["http://ipc.localhost"]);
    }

    fn csp_value(conf: &str) -> String {
        let key = "\"csp\": \"";
        let start = conf.find(key).expect("csp").saturating_add(key.len());
        let end = conf[start..].find('"').expect("csp end") + start;
        conf[start..end].to_string()
    }

    #[test]
    fn config_stays_on_localhost_and_has_no_plugins() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains("127.0.0.1"));
        assert!(!conf.contains("0.0.0.0"));
        assert!(conf.contains("\"withGlobalTauri\": true"));
        assert!(!conf.contains("plugin-shell"));
        assert!(!conf.contains("plugin-fs"));
        assert!(!conf.contains("plugin-http"));
        assert!(!conf.contains("updater"));
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("reqwest"));
        assert!(!cargo.contains("tauri-plugin-shell"));
        assert!(!cargo.contains("tauri-plugin-fs"));
        assert!(!cargo.contains("tauri-plugin-http"));
    }
}

#[cfg(all(test, feature = "shell-test"))]
mod runtime {
    use super::{
        app_version, choose_share, copy_profile, delete_memory, deny_profile, diff_versions,
        export_memory, export_profile, import_profile, list_memory, list_profiles, list_templates,
        list_versions, memory_mode, pin_module, rollback_profile, run_profile, save_profile,
        set_memory_mode, share_status, start_from_template, start_share, turn_off_share,
    };
    use std::time::{Duration, Instant};
    use tauri::Manager;

    /// Registered only in tests. The product handler does not list it.
    #[tauri::command]
    fn not_allowed() -> String {
        String::from("refused")
    }

    #[test]
    fn unlisted_command_is_refused() {
        let app = tauri::test::mock_builder()
            .invoke_handler(tauri::generate_handler![app_version, not_allowed])
            .build(tauri::generate_context!())
            .expect("mock app");
        let webview = match app.get_webview_window("main") {
            Some(window) => window,
            None => tauri::WebviewWindowBuilder::new(
                &app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .build()
            .expect("main window"),
        };
        let url = webview.url().expect("window url");

        let allowed =
            tauri::test::get_ipc_response(&webview, invoke_request("app_version", url.clone()));
        let version = allowed
            .expect("app_version is allowed")
            .deserialize::<String>()
            .expect("version string");
        assert_eq!(version, env!("CARGO_PKG_VERSION"));

        let refused = tauri::test::get_ipc_response(&webview, invoke_request("not_allowed", url));
        let err = refused.expect_err("not_allowed is not on the allow list");
        let text = err.to_string();
        assert!(
            text.to_ascii_lowercase().contains("not allowed")
                || text.to_ascii_lowercase().contains("denied")
                || text.to_ascii_lowercase().contains("permission"),
            "unexpected refusal text: {text}"
        );
    }

    #[test]
    fn page_argument_keys_reach_the_commands() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-ipc-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            perms.set_mode(0o700);
            std::fs::set_permissions(&root, perms).expect("mode");
        }
        let demo = crate::demo::Demo::start_at(&root).expect("demo");
        let app = tauri::test::mock_builder()
            .manage(demo)
            .invoke_handler(tauri::generate_handler![
                app_version,
                list_profiles,
                list_templates,
                start_from_template,
                save_profile,
                run_profile,
                deny_profile,
                export_profile,
                import_profile,
                pin_module,
                list_versions,
                diff_versions,
                rollback_profile,
                copy_profile,
                memory_mode,
                set_memory_mode,
                share_status,
                start_share,
                turn_off_share,
                choose_share,
                list_memory,
                export_memory,
                delete_memory
            ])
            .build(tauri::generate_context!())
            .expect("mock app");
        let webview = match app.get_webview_window("main") {
            Some(window) => window,
            None => tauri::WebviewWindowBuilder::new(
                &app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .build()
            .expect("main window"),
        };
        let url = webview.url().expect("window url");
        let started = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "start_from_template",
                url.clone(),
                serde_json::json!({ "templateId": "research" }),
            ),
        );
        started.expect("templateId is the page key");
        let saved = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "save_profile",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "name": "Research",
                    "kind": "ollama",
                    "modelName": "llama3",
                    "loopDepth": "",
                    "tools": "",
                    "saveChoice": "",
                    "copyId": "",
                    "offlineOnly": "false"
                }),
            ),
        );
        saved.expect("modelName and loopDepth are the page keys");
        let exported = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "export_profile",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let exported = exported.expect("id is the page key");
        let bundle = exported.deserialize::<String>().expect("export text");
        let import_root = std::env::temp_dir().join(format!("meldi-ipc-import-{nanos}"));
        std::fs::create_dir_all(&import_root).expect("import root");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut import_perms = std::fs::metadata(&import_root).expect("meta").permissions();
            import_perms.set_mode(0o700);
            std::fs::set_permissions(&import_root, import_perms).expect("mode");
        }
        let import_demo = crate::demo::Demo::start_at(&import_root).expect("import demo");
        let import_app = tauri::test::mock_builder()
            .manage(import_demo)
            .invoke_handler(tauri::generate_handler![import_profile])
            .build(tauri::generate_context!())
            .expect("import app");
        let import_view = match import_app.get_webview_window("main") {
            Some(window) => window,
            None => tauri::WebviewWindowBuilder::new(
                &import_app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .build()
            .expect("main window"),
        };
        let import_url = import_view.url().expect("window url");
        let imported = tauri::test::get_ipc_response(
            &import_view,
            invoke_args(
                "import_profile",
                import_url,
                serde_json::json!({ "bundle": bundle }),
            ),
        );
        imported.expect("bundle is the page key");
        let pin_root = root.join("modules");
        std::fs::create_dir_all(&pin_root).expect("modules");
        std::fs::write(pin_root.join("search"), b"bytes").expect("module");
        let pinned = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "pin_module",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "moduleId": "search",
                    "version": "1"
                }),
            ),
        );
        pinned.expect("moduleId is the page key");
        let copied = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "copy_profile",
                url.clone(),
                serde_json::json!({
                    "fromId": "research",
                    "toId": "research-copy"
                }),
            ),
        );
        copied.expect("fromId and toId are the page keys");
        let versions = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "list_versions",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let versions = versions.expect("id is the page key for list_versions");
        let version_text = versions.deserialize::<String>().expect("version text");
        assert!(version_text.contains("\"version\":"));
        let saved_again = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "save_profile",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "name": "Research",
                    "kind": "ollama",
                    "modelName": "llama3",
                    "loopDepth": "",
                    "tools": "read_note",
                    "saveChoice": "",
                    "copyId": "",
                    "offlineOnly": "false"
                }),
            ),
        );
        saved_again.expect("saveChoice and copyId are the page keys");
        let diffed = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "diff_versions",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "fromVersion": "1",
                    "toVersion": "4"
                }),
            ),
        );
        let diffed = diffed.expect("fromVersion and toVersion are the page keys");
        let diff_text = diffed.deserialize::<String>().expect("diff text");
        assert_eq!(diff_text, "read_note");
        let rolled = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "rollback_profile",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "version": "1"
                }),
            ),
        );
        rolled.expect("version is the page key for rollback_profile");
        let mode_set = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "set_memory_mode",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "mode": "long-term"
                }),
            ),
        );
        mode_set.expect("id and mode are the page keys");
        let mode_got = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "memory_mode",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let mode_got = mode_got.expect("id is the page key for memory_mode");
        let mode_text = mode_got.deserialize::<String>().expect("mode text");
        assert_eq!(mode_text, "long-term");
        let listed_notes = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "list_memory",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let listed_notes = listed_notes.expect("id is the page key for list_memory");
        let listed_text = listed_notes.deserialize::<String>().expect("notes text");
        assert_eq!(listed_text, "{\"notes\":[]}");
        let exported_notes = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "export_memory",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        exported_notes.expect("id is the page key for export_memory");
        let deleted_notes = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "delete_memory",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        deleted_notes.expect("id is the page key for delete_memory");
        let notes = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "save_profile",
                url.clone(),
                serde_json::json!({
                    "id": "notes",
                    "name": "Notes",
                    "kind": "ollama",
                    "modelName": "llama3",
                    "loopDepth": "",
                    "tools": "",
                    "saveChoice": "",
                    "copyId": "",
                    "offlineOnly": "false"
                }),
            ),
        );
        notes.expect("notes profile");
        let refused = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "start_share",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "receiverId": "notes",
                    "scope": "notes",
                    "confirm": "no"
                }),
            ),
        );
        let refused = refused.expect_err("confirm is required");
        assert!(refused.to_string().contains("sharing needs a confirm"));
        let started = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "start_share",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "receiverId": "notes",
                    "scope": "notes",
                    "confirm": "yes"
                }),
            ),
        );
        started.expect("receiverId, scope, and confirm are the page keys");
        let status = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "share_status",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let status = status.expect("id is the page key for share_status");
        let status_text = status.deserialize::<String>().expect("share text");
        assert!(status_text.contains("\"state\":\"live\""));
        let turned = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "turn_off_share",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        turned.expect("id is the page key for turn_off_share");
        let chosen = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "choose_share",
                url.clone(),
                serde_json::json!({
                    "id": "research",
                    "choice": "Turn sharing back on"
                }),
            ),
        );
        chosen.expect("choice is the page key");
        let after = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "list_versions",
                url.clone(),
                serde_json::json!({ "id": "research" }),
            ),
        );
        let after = after.expect("version list after rollback");
        let after_text = after.deserialize::<String>().expect("version text");
        assert!(after_text.contains("\"version\":"));
        let listed = crate::demo::list_profiles(&import_root).expect("list");
        assert!(listed.contains("\"id\":\"research\""));
        let _ = std::fs::remove_dir_all(&import_root);
        let snake = tauri::test::get_ipc_response(
            &webview,
            invoke_args(
                "start_from_template",
                url,
                serde_json::json!({ "template_id": "software-development" }),
            ),
        );
        let snake_err = snake.expect_err("snake_case keys must not match the command");
        let snake_text = snake_err.to_string();
        assert!(
            snake_text.contains("templateId"),
            "missing argument text: {snake_text}"
        );
        assert!(!snake_text.contains("already saved"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn require_frontend_dist() {
        let index = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist/index.html");
        assert!(
            index.is_file(),
            "app/dist is missing. Run app/ci/build-frontend.sh before window_shows_the_command_version."
        );
    }

    fn invoke_request(cmd: &str, url: tauri::Url) -> tauri::webview::InvokeRequest {
        invoke_args(cmd, url, serde_json::Value::Null)
    }

    fn invoke_args(
        cmd: &str,
        url: tauri::Url,
        body: serde_json::Value,
    ) -> tauri::webview::InvokeRequest {
        tauri::webview::InvokeRequest {
            cmd: cmd.to_string(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url,
            body: tauri::ipc::InvokeBody::Json(body),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        }
    }

    #[test]
    fn window_shows_the_command_version() {
        require_frontend_dist();
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        #[cfg(any(windows, target_os = "linux"))]
        let builder = tauri::Builder::default().any_thread();
        #[cfg(not(any(windows, target_os = "linux")))]
        let builder = tauri::Builder::default();

        let app = builder
            .invoke_handler(tauri::generate_handler![app_version, not_allowed])
            .build(tauri::generate_context!())
            .expect("app");
        let handle = app.handle().clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = read_window(&handle);
            let _ = tx.send(result);
            handle.exit(0);
        });
        let _code = app.run_return(|_, _| {});
        let page = rx.recv().expect("window result");
        assert_eq!(
            page.text,
            env!("CARGO_PKG_VERSION"),
            "the window did not show the command result; last={}; resources: {:?}",
            page.last,
            page.resources
        );
        for name in &page.resources {
            assert!(
                is_local_asset(name),
                "page load requested a non-local URL: {name}"
            );
        }
    }

    struct PageLoad {
        text: String,
        resources: Vec<String>,
        last: String,
    }

    fn read_window(handle: &tauri::AppHandle) -> PageLoad {
        let deadline = Instant::now() + Duration::from_secs(20);
        let script = "(() => { const el = document.getElementById('version'); const text = el ? el.textContent : ''; const names = performance.getEntriesByType('resource').map((entry) => entry.name); const html = document.documentElement ? document.documentElement.outerHTML : ''; const boot = document.documentElement ? (document.documentElement.dataset.bootError || '') : ''; return { text: text, names: names, href: String(location.href), body: html, boot: boot }; })()";
        let mut last = String::from("no sample");
        let mut empty_pages = 0;
        while Instant::now() < deadline {
            let Some(window) = handle.get_webview_window("main") else {
                last = String::from("no window");
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let script = script.to_string();
            let eval_window = window.clone();
            if window
                .run_on_main_thread(move || {
                    let _ = eval_window.eval_with_callback(script, move |value| {
                        let _ = tx.send(value);
                    });
                })
                .is_err()
            {
                last = String::from("main thread refused");
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let Ok(raw) = rx.recv_timeout(Duration::from_secs(2)) else {
                last = String::from("eval timed out");
                continue;
            };
            last = raw.clone();
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let text = value
                .get("text")
                .and_then(|item| item.as_str())
                .unwrap_or("")
                .to_string();
            let resources = value
                .get("names")
                .and_then(|item| item.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            if text.is_empty() {
                empty_pages += 1;
                if empty_pages >= 8 {
                    return PageLoad {
                        text,
                        resources,
                        last,
                    };
                }
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            return PageLoad {
                text,
                resources,
                last,
            };
        }
        PageLoad {
            text: String::new(),
            resources: Vec::new(),
            last,
        }
    }

    fn is_local_asset(name: &str) -> bool {
        let Some((scheme, rest)) = name.split_once("://") else {
            return true;
        };
        if scheme == "data" || scheme == "tauri" || scheme == "asset" || scheme == "ipc" {
            return true;
        }
        if scheme != "http" {
            return false;
        }
        let host = rest.split(['/', ':', '?']).next().unwrap_or("");
        matches!(
            host,
            "tauri.localhost" | "ipc.localhost" | "asset.localhost" | "localhost" | "127.0.0.1"
        )
    }
}
