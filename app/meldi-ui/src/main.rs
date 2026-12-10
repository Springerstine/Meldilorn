// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod bind;

#[cfg(not(target_arch = "wasm32"))]
use leptos as _;

fn main() {
    #[cfg(target_arch = "wasm32")]
    mount();
    #[cfg(not(target_arch = "wasm32"))]
    println!("meldi-ui: build this crate for wasm32-unknown-unknown.");
}

#[cfg(target_arch = "wasm32")]
fn mount() {
    leptos::mount::mount_to_body(App);
}

#[cfg(target_arch = "wasm32")]
#[leptos::prelude::component]
fn App() -> impl leptos::prelude::IntoView {
    use bind::app_version;
    use leptos::prelude::*;
    use wasm_bindgen_futures::spawn_local;

    let (version, set_version) = signal(String::new());
    spawn_local(async move {
        let text = match app_version().await {
            Ok(value) => value.as_string().unwrap_or_default(),
            Err(_) => String::from("The desktop shell did not answer."),
        };
        set_version.set(text);
    });
    view! {
        <main>
            <p id="version">{version}</p>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    #[test]
    fn bind_uses_the_public_invoke() {
        let source = include_str!("bind.rs");
        assert!(source.contains("__TAURI__"));
        assert!(source.contains("core"));
        assert!(source.contains("invoke"));
        assert!(source.contains("app_version"));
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
}
