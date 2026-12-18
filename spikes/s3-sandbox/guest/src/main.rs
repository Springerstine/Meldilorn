// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Wasmtime guest for spike S3. Stdio carries one JSON-RPC request.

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
