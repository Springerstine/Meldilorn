// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

#[cfg(feature = "web")]
mod app;
#[cfg(feature = "web")]
mod diff;
#[cfg(feature = "web")]
mod graph;
#[cfg(feature = "web")]
mod measure;

#[cfg(all(not(feature = "web"), not(feature = "desktop")))]
use dioxus as _;

#[cfg(feature = "desktop")]
compile_error!("Dioxus desktop stays gated until the glib crate is >= 0.20 (RUSTSEC-2024-0429).");

fn main() {
    #[cfg(feature = "web")]
    {
        measure::mark_start();
        dioxus::launch(app::app);
    }
    #[cfg(not(feature = "web"))]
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
        assert!(graph.contains("aria_label"));
        assert!(graph.contains("tabindex"));
        assert!(graph.contains("graph_command_from_key"));
        assert!(diff.contains("aria_label"));
        assert!(diff.contains("tabindex"));
        assert!(diff.contains("diff_command_from_key"));
    }

    #[test]
    fn desktop_feature_does_not_enable_the_desktop_renderer() {
        let cargo = include_str!("../Cargo.toml");
        assert!(cargo.contains("desktop = []"));
        assert!(!cargo.contains("\"dioxus/desktop\""));
        let main = include_str!("main.rs");
        assert!(main.contains("glib crate is >= 0.20"));
    }

    #[test]
    fn crate_does_not_name_a_network_client() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("reqwest"));
        assert!(!cargo.contains("pyo3"));
    }
}
