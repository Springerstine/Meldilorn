// SPDX-License-Identifier: Apache-2.0 OR MIT

use meldi_core::echo_module::{
    handle_echo_line, run_echo_sample, ECHO_MODULE_NAME, ECHO_REQUEST_LINE,
};
use meldi_core::testkit::{
    run_contract_suite, run_echo_sample as testkit_echo, ContractSubject, EchoSample,
    FakeMathModel, FakeProofChecker,
};
use meldi_core::{
    accept_proved, check_module_start, check_request_frame, parse_line, parse_untrusted_output,
    Approval, CheckCandidate, ContainerRuntime, HostedClientError, LocalImage, ModuleContract,
    ModuleGateError, ModuleHostError, ModuleStartPlan, PermissionManifest, ProofCheckerPort,
    ProofError, ProofVerdict, JSONRPC_LINE_MAX, MODULE_TIMEOUT, REQUIRED_KX_GROUP,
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

#[test]
fn a_sorry_proof_is_not_proved() {
    let goal = "True";
    let mut checker = FakeProofChecker::sorry(goal);
    let candidate = CheckCandidate {
        goal: goal.to_string(),
        source: "theorem t : True := sorry".to_string(),
    };
    let result = checker.check(&candidate).expect("fake");
    assert_ne!(result.verdict, ProofVerdict::Proved);
    assert!(result.has_sorry);
    assert!(accept_proved(goal, goal, &result, true, false).is_err());
}

#[test]
fn a_timeout_is_not_proved() {
    let goal = "True";
    let mut checker = FakeProofChecker::timeout(goal);
    let candidate = CheckCandidate {
        goal: goal.to_string(),
        source: "theorem t : True := trivial".to_string(),
    };
    let result = checker.check(&candidate).expect("fake");
    assert_eq!(result.verdict, ProofVerdict::Timeout);
    assert_ne!(result.verdict, ProofVerdict::Proved);
    assert_eq!(
        accept_proved(goal, goal, &result, true, false),
        Err(ProofError::Timeout)
    );
}

#[test]
fn a_hosted_call_without_x25519mlkem768_is_refused() {
    let mut model = FakeMathModel::new(false, true, Some("X25519"), "answer");
    assert_eq!(
        model.complete_hosted("goal"),
        Err(ProofError::Hosted(HostedClientError::ClassicalFallback))
    );
    assert_eq!(model.hosted_calls(), 0);
}

#[test]
fn an_offline_only_profile_makes_no_hosted_call() {
    let mut model = FakeMathModel::new(true, true, Some(REQUIRED_KX_GROUP), "answer");
    assert_eq!(
        model.complete_hosted("goal"),
        Err(ProofError::Hosted(HostedClientError::OfflineOnly))
    );
    assert_eq!(model.hosted_calls(), 0);
    assert_eq!(model.complete_local("goal"), "answer");
    assert_eq!(model.local_calls(), 1);
    assert_eq!(model.hosted_calls(), 0);
}

#[cfg(unix)]
#[test]
fn the_file_store_and_hash_chain_round_trip() {
    use meldi_core::{
        proof_hash_hex, HashChainProofLog, ModuleProofStore, ProofLogPort, ProofStorePort,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("meldi-w4c-suite-{nanos}"));
    let mut store = ModuleProofStore::open(root.join("store")).expect("store");
    let mut checker = FakeProofChecker::timeout("True");
    let candidate = CheckCandidate {
        goal: "True".to_string(),
        source: "timeout".to_string(),
    };
    let record = checker.check(&candidate).expect("check");
    store
        .save_attempt(&record.goal_hash, &record)
        .expect("save");
    assert_eq!(
        store.load_attempts(&record.goal_hash).expect("load"),
        vec![record]
    );

    let mut log = HashChainProofLog::open(root.join("log")).expect("log");
    let entry = log.append_content("goal", "True").expect("append");
    assert_eq!(entry.content_hash, proof_hash_hex("True"));
    assert_eq!(
        log.load_content(&entry.content_hash).expect("content"),
        "True"
    );
    assert_eq!(log.append(&entry), Err(ProofError::NotProved));
    let _ = std::fs::remove_dir_all(&root);
}
