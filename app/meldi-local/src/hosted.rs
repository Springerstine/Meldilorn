// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

//! Hosted model client stub. Wave 2-B fills this module.
//! TLS 1.3 only. The only accepted group is X25519MLKEM768.
//! A missing group fails closed. There is no classical fallback.
//! This stub does not open a socket.

use meldi_core::hosted::{
    allow_hosted_call, require_hosted_tls, HostedAnswer, HostedClientError, HostedModelPort,
    HostedTarget,
};

/// Wave 0 hosted client. It refuses every call until Wave 2-B fills it.
pub struct HostedClient;

impl HostedClient {
    pub fn new() -> Self {
        Self
    }

    /// Check offline-only, then the TLS group, then fail closed on the stub.
    pub fn complete_checked(
        &self,
        offline_only: bool,
        tls13: bool,
        group: Option<&str>,
        target: &HostedTarget<'_>,
    ) -> Result<HostedAnswer, HostedClientError> {
        allow_hosted_call(offline_only)?;
        require_hosted_tls(tls13, group)?;
        self.complete(target)
    }
}

impl Default for HostedClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HostedModelPort for HostedClient {
    fn complete(&self, _target: &HostedTarget<'_>) -> Result<HostedAnswer, HostedClientError> {
        Err(HostedClientError::Stub)
    }
}

#[cfg(test)]
mod tests {
    use super::HostedClient;
    use meldi_core::hosted::{HostedClientError, HostedTarget, REQUIRED_KX_GROUP};
    use meldi_core::hosted_profile::HostedKind;

    fn target() -> HostedTarget<'static> {
        HostedTarget {
            kind: HostedKind::OpenAi,
            model: "gpt-test",
            key_name: "openai/home",
            prompt: "hi",
        }
    }

    #[test]
    fn offline_only_refuses_before_tls() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(true, true, Some(REQUIRED_KX_GROUP), &target()),
            Err(HostedClientError::OfflineOnly)
        );
    }

    #[test]
    fn a_classical_group_fails_closed() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(false, true, Some("X25519"), &target()),
            Err(HostedClientError::ClassicalFallback)
        );
        assert_eq!(
            client.complete_checked(false, true, None, &target()),
            Err(HostedClientError::ClassicalFallback)
        );
    }

    #[test]
    fn tls_1_2_fails_closed() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(false, false, Some(REQUIRED_KX_GROUP), &target()),
            Err(HostedClientError::TlsFailed)
        );
    }

    #[test]
    fn the_stub_still_fails_closed_after_the_pq_check() {
        let client = HostedClient::new();
        assert_eq!(
            client.complete_checked(false, true, Some(REQUIRED_KX_GROUP), &target()),
            Err(HostedClientError::Stub)
        );
    }
}
