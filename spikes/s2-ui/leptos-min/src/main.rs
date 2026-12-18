// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

use spike_s2_screen::{status_line, title};

#[cfg(not(target_arch = "wasm32"))]
use leptos as _;

#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;

#[cfg(target_arch = "wasm32")]
#[component]
fn App() -> impl IntoView {
    let heading = title();
    let status = status_line();
    view! {
        <main>
            <h1>{heading}</h1>
            <p>{status}</p>
        </main>
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        leptos::mount::mount_to_body(App);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        println!("{}\n{}", title(), status_line());
    }
}

#[cfg(test)]
mod tests {
    use spike_s2_screen::{status_line, title};

    #[test]
    fn screen_matches_shared_spec() {
        assert_eq!(title(), spike_s2_screen::lines()[0]);
        assert_eq!(status_line(), spike_s2_screen::lines()[1]);
    }

    #[test]
    fn crate_does_not_name_a_network_client() {
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("reqwest"));
    }
}
