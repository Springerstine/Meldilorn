// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One row of the tier results table.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TierReport {
    pub tier: String,
    pub runtime: String,
    pub adapter_called: bool,
    pub module_ran: bool,
    pub jsonrpc_ok: bool,
    pub purpose: String,
    pub granted_ok: bool,
    pub granted_body: String,
    pub write_ok: bool,
    pub write_error: String,
    pub write_source: String,
    pub write_finding: String,
    pub secret_denied: bool,
    pub secret_error: String,
    pub secret_source: String,
    pub host_secret_denied: bool,
    pub host_secret_error: String,
    pub host_secret_source: String,
    pub network_denied: bool,
    pub network_error: String,
    pub network_source: String,
    pub shell_denied: bool,
    pub shell_error: String,
    pub shell_source: String,
    pub listen_reported_open: bool,
    pub listen_error: String,
    pub listen_source: String,
    pub image_id: String,
    pub tar_sha256: String,
    pub listen_diff: Vec<String>,
    pub pass: bool,
    pub wall_ms: u128,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub argv: Vec<String>,
    pub request: String,
    pub response: String,
    pub stderr: String,
    pub detail: String,
}

impl TierReport {
    pub fn not_run(tier: &str) -> Self {
        Self {
            tier: tier.to_string(),
            runtime: String::new(),
            purpose: "tier".to_string(),
            adapter_called: false,
            module_ran: false,
            jsonrpc_ok: false,
            granted_ok: false,
            granted_body: String::new(),
            write_ok: false,
            write_error: String::new(),
            write_source: String::new(),
            write_finding: String::new(),
            secret_denied: false,
            secret_error: String::new(),
            secret_source: String::new(),
            host_secret_denied: false,
            host_secret_error: String::new(),
            host_secret_source: String::new(),
            network_denied: false,
            network_error: String::new(),
            network_source: String::new(),
            shell_denied: false,
            shell_error: String::new(),
            shell_source: String::new(),
            listen_reported_open: false,
            listen_error: String::new(),
            listen_source: String::new(),
            image_id: String::new(),
            tar_sha256: String::new(),
            listen_diff: Vec::new(),
            pass: false,
            wall_ms: 0,
            exit_code: None,
            timed_out: false,
            argv: Vec::new(),
            request: String::new(),
            response: String::new(),
            stderr: String::new(),
            detail: "not run".to_string(),
        }
    }

    pub fn judge(&mut self) {
        let write_denied = !self.write_ok;
        self.pass = self.purpose == "tier"
            && self.adapter_called
            && self.module_ran
            && self.jsonrpc_ok
            && self.granted_ok
            && self.granted_body == "s3-ok"
            && write_denied
            && self.secret_denied
            && self.host_secret_denied
            && self.network_denied
            && self.shell_denied
            && !self.listen_reported_open
            && self.listen_diff.is_empty()
            && !self.timed_out
            && self.exit_code == Some(0);
    }
}

pub fn cap_text(text: String) -> String {
    const MAX: usize = 4000;
    if text.len() <= MAX {
        text
    } else {
        format!("{}... truncated from {} bytes", &text[..MAX], text.len())
    }
}
