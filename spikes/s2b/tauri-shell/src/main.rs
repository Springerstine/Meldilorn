// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

fn main() {
    #[cfg(feature = "shell")]
    run_shell();
    #[cfg(not(feature = "shell"))]
    {
        println!("spike-s2b-tauri: the shell feature is off.");
        println!("Build it with: cargo build -p spike-s2b-tauri --features shell --release");
    }
}

#[cfg(feature = "shell")]
fn run_shell() {
    tauri::Builder::default()
        .on_page_load(|_webview, payload| {
            println!("PAGE_LOAD {}", payload.url());
        })
        .invoke_handler(tauri::generate_handler![spike_record])
        .run(tauri::generate_context!())
        .expect("tauri shell failed");
}

#[cfg(feature = "shell")]
#[tauri::command]
fn spike_record(line: String) {
    let Ok(path) = std::env::var("SPIKE_RECORD") else {
        return;
    };
    if path.starts_with('/') || path.contains("..") {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{line}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shell_feature_is_opt_in() {
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("tauri/custom-protocol"));
        assert!(!cargo.contains("pyo3"));
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains("\"withGlobalTauri\": false"));
        let caps = include_str!("../capabilities/default.json");
        assert!(caps.contains("allow-spike-record"));
        assert!(!caps.contains("core:default"));
    }
}
