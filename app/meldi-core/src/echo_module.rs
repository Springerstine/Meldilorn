// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sample echo module path for the later `testkit` feature.
//! This file builds only with `testkit`. It does not start a process.

/// Stable sample module name. The later testkit host uses this path.
pub const ECHO_MODULE_NAME: &str = "echo";

/// Frozen sample request. One JSON-RPC 2.0 object. No trailing second line.
pub const ECHO_REQUEST_LINE: &str =
    "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}";

/// Return the sample reply line. Wave 0 does not spawn the sample.
pub fn echo_reply_line(params: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"{params}\"}}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonrpc::parse_line;

    #[test]
    fn the_sample_request_is_one_jsonrpc_line() {
        assert_eq!(ECHO_MODULE_NAME, "echo");
        parse_line(ECHO_REQUEST_LINE).expect("request");
        let reply = echo_reply_line("ping");
        parse_line(&reply).expect("reply");
        assert!(reply.contains("ping"));
    }
}
