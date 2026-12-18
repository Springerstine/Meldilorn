// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Native probe for the Podman and Docker tiers.
//! The container runtime is the fence. This process is the module.

#[path = "../../guest/src/probe_body.rs"]
mod probe_body;

use std::io::{self, Read, Write};

fn main() {
    let mut raw = String::new();
    if let Err(err) = io::stdin().read_to_string(&mut raw) {
        let body = probe_body::run_probe(&format!("stdin read failed: {err}"));
        let _ = writeln!(io::stdout(), "{body}");
        return;
    }
    let body = probe_body::run_probe(&raw);
    let _ = writeln!(io::stdout(), "{body}");
}
