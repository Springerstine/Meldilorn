// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Hosted shell commands stub. Wave 2-C fills these commands.
//! The later merge wires these commands.
//! This module does not open a socket. It does not store a secret.

/// Wave 0 stub. The later merge calls the key store and the hosted client.
pub fn hosted_commands_ready() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::hosted_commands_ready;

    #[test]
    fn hosted_commands_stay_unwired() {
        assert!(!hosted_commands_ready());
    }
}
