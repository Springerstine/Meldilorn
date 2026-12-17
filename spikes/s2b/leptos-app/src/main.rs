// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod diff;
#[cfg(target_arch = "wasm32")]
mod graph;
#[cfg(target_arch = "wasm32")]
mod measure;

#[cfg(not(target_arch = "wasm32"))]
use leptos as _;

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        measure::mark_start();
        leptos::mount::mount_to_body(app::App);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        println!("{}", spike_s2b_fixtures::heading());
        println!("{}", spike_s2b_fixtures::graph_summary());
        println!("{}", spike_s2b_fixtures::diff_summary());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn screen_sources_name_controls_and_keys() {
        let graph = include_str!("graph.rs");
        let diff = include_str!("diff.rs");
        assert!(graph.contains("aria-label"));
        assert!(graph.contains("tabindex"));
        assert!(graph.contains("graph_command_from_key"));
        assert!(diff.contains("aria-label"));
        assert!(diff.contains("tabindex"));
        assert!(diff.contains("diff_command_from_key"));
    }

    #[test]
    fn crate_does_not_name_a_network_client() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("reqwest"));
        assert!(!cargo.contains("pyo3"));
    }
}
