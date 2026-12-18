// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

use spike_s2_screen::{status_line, title};

#[cfg(not(any(feature = "web", feature = "desktop")))]
use dioxus as _;

#[cfg(any(feature = "web", feature = "desktop"))]
use dioxus::prelude::*;

#[cfg(any(feature = "web", feature = "desktop"))]
fn app() -> Element {
    let heading = title();
    let status = status_line();
    rsx! {
        main {
            h1 { "{heading}" }
            p { "{status}" }
        }
    }
}

fn main() {
    #[cfg(any(feature = "web", feature = "desktop"))]
    {
        dioxus::launch(app);
    }
    #[cfg(not(any(feature = "web", feature = "desktop")))]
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
        assert!(!cargo.contains("pyo3"));
    }
}
