// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Read the host listen set from `/proc`. The spike compares the set
//! before a tier run and after that run.
//!
//! This file does not bound guest output. The host reads all output
//! into memory (process.rs:128-131) and stores at most 4000 bytes of
//! it (report.rs:115-121).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub fn listening_set() -> Result<BTreeSet<String>, String> {
    let mut set = BTreeSet::new();
    for path in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if !Path::new(path).exists() {
            continue;
        }
        let text = fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))?;
        for (index, line) in text.lines().enumerate() {
            if index == 0 {
                continue;
            }
            let mut parts = line.split_whitespace();
            let _slot = parts.next();
            let local = parts.next().unwrap_or("");
            let _remote = parts.next();
            let state = parts.next().unwrap_or("");
            if state == "0A" {
                set.insert(format!("{path}:{local}"));
            }
        }
    }
    Ok(set)
}

pub fn listen_diff(before: &BTreeSet<String>, after: &BTreeSet<String>) -> Vec<String> {
    after.difference(before).cloned().collect()
}
