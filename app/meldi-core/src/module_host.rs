// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 module host stub for modules that are not MCP tools.
//! ADR-0016 picks this protocol. Wave 0 does not spawn a module.
//! The host treats module output as untrusted data.
//! MCP stays a separate path. This wave does not add `rmcp`.

use crate::contract::PermissionManifest;
use crate::grant::Approval;
use crate::jsonrpc::{parse_untrusted_output, JsonRpcError, MODULE_TIMEOUT};
use crate::module_gate::{start_checked, ModuleGateError, ModuleStartPlan};
use crate::port::SandboxPort;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleHostError {
    Gate(ModuleGateError),
    Frame(JsonRpcError),
    Timeout,
    Stub,
}

/// Check one request frame. Wave 0 does not spawn a module.
pub fn check_request_frame(request_line: &str) -> Result<(), ModuleHostError> {
    if MODULE_TIMEOUT.is_zero() {
        return Err(ModuleHostError::Timeout);
    }
    parse_untrusted_output(request_line).map_err(ModuleHostError::Frame)?;
    Err(ModuleHostError::Stub)
}

/// Host one non-MCP module. Wave 0 checks the frame, then returns stub.
#[allow(dead_code)]
pub(crate) fn call_stdio(
    approval: Approval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &mut dyn SandboxPort,
    request_line: &str,
) -> Result<String, ModuleHostError> {
    if MODULE_TIMEOUT.is_zero() {
        return Err(ModuleHostError::Timeout);
    }
    parse_untrusted_output(request_line).map_err(ModuleHostError::Frame)?;
    start_checked(approval, manifest, offline_only, plan, port).map_err(ModuleHostError::Gate)?;
    Err(ModuleHostError::Stub)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonrpc::JsonRpcError;
    use crate::module_gate::{ContainerRuntime, LocalImage, ModuleStartPlan};
    use crate::port::SpyPort;

    fn manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            sandbox_backends: vec!["podman".to_string()],
        }
    }

    fn plan() -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "/tmp/scratch").expect("plan")
    }

    #[test]
    fn a_bad_frame_does_not_start_the_adapter() {
        let mut spy = SpyPort::default();
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut spy,
            "not-json",
        )
        .expect_err("frame");
        assert_eq!(err, ModuleHostError::Frame(JsonRpcError::NotObject));
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_good_frame_still_stops_at_the_stub() {
        let mut spy = SpyPort::default();
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut spy,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
        )
        .expect_err("stub");
        assert_eq!(err, ModuleHostError::Gate(ModuleGateError::Adapter));
        assert_eq!(spy.start_calls, 1);
    }
}
