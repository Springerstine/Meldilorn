// SPDX-License-Identifier: Apache-2.0 OR MIT

use meldi_core::echo_module::{
    handle_echo_line, run_echo_sample, ECHO_MODULE_NAME, ECHO_REQUEST_LINE,
};
use meldi_core::testkit::{
    run_contract_suite, run_echo_sample as testkit_echo, ContractSubject, EchoSample,
};
use meldi_core::{
    check_module_start, check_request_frame, parse_line, parse_untrusted_output, Approval,
    ContainerRuntime, LocalImage, ModuleContract, ModuleGateError, ModuleHostError,
    ModuleStartPlan, PermissionManifest, JSONRPC_LINE_MAX, MODULE_TIMEOUT,
};

struct OwnTool;

impl ContractSubject for OwnTool {
    fn contract(&self) -> ModuleContract {
        ModuleContract {
            module_type: "tool".to_string(),
            version: "1.0.0".to_string(),
            config_schema: "tool.schema.json".to_string(),
            manifest: Some(PermissionManifest {
                files: Vec::new(),
                network: false,
                shell: false,
                secrets: Vec::new(),
                methods: Vec::new(),
                sandbox_backends: Vec::new(),
            }),
        }
    }

    fn call(&self) -> Result<String, String> {
        Ok("ready".to_string())
    }
}

fn echo_manifest() -> PermissionManifest {
    PermissionManifest {
        files: Vec::new(),
        network: false,
        shell: false,
        secrets: Vec::new(),
        methods: vec!["echo".to_string()],
        sandbox_backends: vec!["podman".to_string()],
    }
}

fn echo_plan() -> ModuleStartPlan {
    let image = LocalImage::parse(
        "meldi-echo",
        "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    )
    .expect("image");
    ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "suite", "echo").expect("plan")
}

#[test]
fn the_developer_example_has_no_failures() {
    assert!(run_contract_suite(&OwnTool).is_empty());
}

#[test]
fn the_echo_sample_runs_through_testkit() {
    assert_eq!(ECHO_MODULE_NAME, "echo");
    parse_line(ECHO_REQUEST_LINE).expect("request");
    check_request_frame(ECHO_REQUEST_LINE).expect("frame");
    let reply = run_echo_sample().expect("echo");
    parse_untrusted_output(&reply).expect("output");
    assert!(reply.contains("ping"));
    assert_eq!(testkit_echo().expect("testkit"), reply);
    assert!(run_contract_suite(&EchoSample).is_empty());
}

#[test]
fn a_second_jsonrpc_line_fails_closed() {
    let line =
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n{\"jsonrpc\":\"2.0\",\"id\":2}\n";
    assert_eq!(
        check_request_frame(line),
        Err(ModuleHostError::Frame(meldi_core::JsonRpcError::NotObject))
    );
}

#[test]
fn a_long_jsonrpc_line_fails_closed() {
    let mut line = String::from("{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"");
    line.push_str(&"a".repeat(JSONRPC_LINE_MAX));
    line.push_str("\"}\n");
    assert_eq!(
        parse_untrusted_output(&line),
        Err(meldi_core::JsonRpcError::TooLong)
    );
}

#[test]
fn deny_leaves_the_module_start_closed() {
    let err = check_module_start(Approval::Deny, &echo_manifest(), false, &echo_plan())
        .expect_err("deny");
    assert_eq!(err, ModuleGateError::OwnerDenied);
}

#[test]
fn the_echo_handler_refuses_an_unknown_method() {
    let reply =
        handle_echo_line("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"other\"}\n").expect("reply");
    parse_untrusted_output(&reply).expect("output");
    assert!(reply.contains("Method not found"));
}

#[test]
fn the_module_timeout_is_thirty_seconds() {
    assert_eq!(MODULE_TIMEOUT.as_secs(), 30);
    assert_eq!(JSONRPC_LINE_MAX, 4096);
}
