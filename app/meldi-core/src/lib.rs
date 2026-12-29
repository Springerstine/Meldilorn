// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Core grant check and granted-path hold.
//! The core stores the read approval. `record_read` is crate-private.
//! `apply_read` takes a grant id.
//! The core canonicalizes the host file and opens that regular file.
//! A non-unix host returns `HostPlatformUnsupported`.
//! Container binding then fails closed. The core emits no mount.
//! A Wasmtime CLI hold is `PathHold::NotReadOnly`. The core returns that error
//! and leaves `SandboxPort` uncalled.
//! The profile store saves, diffs, rolls back, and copies a profile.
//! Profile files are strict JSON. The codec sits behind a port.
//! Memory is per profile. The file-store adapter owns the SQLite file.
//! A private staging copy reads a checked fd. It emits no mount.
//! The local model port does not open a socket. The model adapter does.
//! The sandbox adapter crate starts a local digest-pinned image after the
//! core permission check. JSON-RPC 2.0 uses one object per line on the
//! started container stdin and stdout.
//! The math module crate runs Lean batch checks inside that container.
//! This crate does not spawn Lean.
//! This crate does not sign.
//! The contract suite is the `testkit` feature. It is off by default.

#![forbid(unsafe_code)]

mod agent_loop;
mod bench;
mod container;
mod contract;
#[cfg(feature = "testkit")]
pub mod echo_module;
mod grant;
mod hold;
mod host_file;
pub mod hosted;
pub mod hosted_profile;
mod jsonrpc;
pub mod keystore;
mod memory;
mod model;
mod model_picker;
mod module_gate;
mod module_host;
mod offline;
mod owner_fs;
mod persona;
mod port;
mod profile;
mod proof;
mod proof_check;
mod proof_fs;
mod proof_log;
mod proof_loop;
mod proof_store;
mod safety;
mod share;
mod stage;
mod stage_fs;
#[cfg(feature = "testkit")]
pub mod testkit;
mod tool_catalog;
mod trust;
mod ui;
mod workflow;

// Domain types stay public with the default build. The checks stay in `testkit`.
pub use agent_loop::{
    decode_pause_view, encode_pause_view, note_name_ok, resume_tool_loop, run_tool_loop,
    start_loop, tool_input_ok, AskDeclared, LoopCall, LoopError, LoopResult, PauseToken, ToolDeny,
    ToolHost, DEFAULT_PROFILE_TOOLS, LIST_NOTES_CAP, LOOP_BUDGET, NOTE_NAME_MAX, TOOL_OUTPUT_CAP,
};
pub use bench::{
    llama_completion_envelope, parse_peak_working_set, passing_answer, peak_rss_from_status,
    peak_rss_in_gate, read_peak_rss_file, record_with_rss, run_bench, run_timed, tool_suite,
    BenchError, BenchInput, BenchSample, BenchSamplePort, BenchSummary, FieldKind, FieldSpec,
    TimedRecord, TimedRequest, ToolCase, NANBEIGE_42, NANBEIGE_43, REPEATS_MAX, RSS_GATE_BYTES,
    SPARK_X26, STATUS_READ_CAP, WARMUP_MAX,
};
pub use container::{
    check_scratch_host, confirm_scratch_mount, module_scratch_root, prepare_module_scratch,
};
pub use contract::{ModuleContract, PermissionManifest, ACCEPTED_MAJOR, MODULE_TYPES};
pub use grant::{
    check_network_grant, Approval, Core, CoreDeny, CoreError, FileRule, GrantId, Manifest,
    OpenedGrant,
};
pub use hold::{plan_granted_path, HoldError, PathHold, PathHoldPlan, SandboxTier};
pub use hosted::{
    allow_hosted_call, ready_hosted_call, require_hosted_tls, HostedAnswer, HostedClientError,
    HostedModelPort, HostedTarget, StubHostedClient, REQUIRED_KX_GROUP,
};
pub use hosted_profile::{
    hosted_model_value, hosted_ready, parse_hosted_model, HostedKind, HostedModelRef,
    HOSTED_MODEL_KEYS,
};
pub use jsonrpc::{
    encode_json_string, parse_line, parse_untrusted_output, request_id_text, request_math_start,
    request_method, request_params_text, response_id_text, response_result_text, JsonRpcError,
    JSONRPC_LINE_MAX, MODULE_TIMEOUT,
};
pub use keystore::{KeyName, KeystoreError, KeystorePort, SecretBytes, HOSTED_PROVIDERS};
pub use memory::{MemoryError, MemoryMode, MemoryPort, MemoryRow, MemoryStore};
pub use model::{
    decode_run_view, encode_run_view, ClientError, LocalAnswer, LocalKind, LocalModelPort,
    LocalTarget, LoopDepth, LoopDepthStatus, ModelRef,
};
pub use model_picker::{
    endpoint_allowed, parse_local_model, profile_with_model, view_for as model_picker_view,
    DEFAULT_LLAMA_URL, DEFAULT_OLLAMA_URL, LOCAL_KINDS,
};
pub use module_gate::{
    check_method_permission, check_module_start, local_image_ref, start_checked, stop_checked,
    ContainerRuntime, LocalImage, ModuleApproval, ModuleGateError, ModuleStartPlan,
};
pub use module_host::{
    call_stdio, check_request_frame, start_session, MemoryWrite, ModuleHostError, ModuleSession,
};
pub use offline::{
    allow_model_call, allow_profile_run, modules_that_need_network, tool_is_local, url_is_loopback,
};
pub use persona::{text_ok, text_or_empty, view_for as persona_view_for, with_text, TEXT_CAP};
pub use port::{CheckedStart, ModuleStdioPipes, SandboxPort};
pub use profile::{
    chat_stream_chunk, check_imported_profile, check_pin, export_profile, import_profile,
    instantiate, llama_assistant_text, pin_module, profile_list_rows, read_profile_id_ok,
    save_conflict_labels, saved_profile_id_ok, starter_templates, BundleError, ChatChunk,
    CountField, ImportedProfile, ModulePin, PlainDiff, Profile, ProfileListRow, ProfileStore,
    SaveChoice, StarterTemplate, StoreError, Version, PAYLOAD_CAP,
};
pub use proof::{
    accept_proved, proof_hash_hex, ready_math_hosted_call, refuse_check_network, CheckCandidate,
    CheckResult, ProofCheckerPort, ProofError, ProofLimits, ProofLogEntry, ProofLogPort,
    ProofStorePort, ProofVerdict, StubProofChecker, StubProofLog, StubProofStore, ALLOWED_AXIOMS,
    MATH_MODEL_METHOD, MATH_START_METHOD, PROOF_HASH, VERIFIER_DISABLED_REASON,
};
pub use proof_check::{
    checked_statement, comparator_paranoid_argv, fresh_batch_verdict, lean_batch_argv, BatchOutput,
    CheckPins, LeanBatchChecker, LeanBatchRunner, CANDIDATE_FILE, CHALLENGE_FILE, GOAL_MAX,
    HARNESS_FILE, LAKE_PROGRAM, SOURCE_MAX,
};
pub use proof_log::HashChainProofLog;
pub use proof_loop::{
    run_proof_loop, run_proof_loop_stub, OwnerStopPort, ProofLoopBudget, ProofLoopCall,
    ProofLoopResult, ProofLoopStop, ProofModelPort,
};
pub use proof_store::ModuleProofStore;
pub use safety::{
    AuditError, AuditPort, AuditRow, Decision, LoopDepthAudit, ModelRunNote, Outcome, PolicyPort,
    Rule, SafetyError, SafetyProfile, SecretName,
};
pub use share::{
    confirm_profile_name, owner_id_from_bytes, parse_scope_name, sharing_text_ok, ShareAudit,
    ShareChoice, ShareDeny, ShareGate, ShareParts, DECIDE_LATER, END_WITH_NO_COPY, GIVE_A_COPY,
    TURN_SHARING_BACK_ON,
};
pub use stage::{
    init_staging, init_with, owner_data_dir, stage_checked_fd, stage_with_port, staged_mount_plan,
    staging_dir, startup_sweep, sweep_with_port, NodeKind, StageError, StageFs, StagedCopy,
};
pub use tool_catalog::{
    catalog_rows, effective_rule, is_catalog_tool, permission_text, policy_rows_for,
    with_stored_rule, with_tool_enabled, CatalogError, CATALOG_TOOLS, NEEDS_NETWORK,
    STAYS_ON_THIS_COMPUTER,
};
pub use trust::{
    parse_envelope, parse_keyset, parse_revocation_ids, signed_message, EnvelopeKind,
    ParsedEnvelope, ParsedKeyset, TrustDeny, TrustKey, TrustKind, TrustSigner, TrustVerifier,
    DIGEST_LEN, ENVELOPE_LEN, KEY_ID_LEN,
};
pub use ui::{
    catalog_rows_for, ModelPickerView, PersonaView, PolicyRow, ProfileEditor, ProfileSummary,
    ToolCatalogRow, UiPort,
};
pub use workflow::{
    visible_diff, DiffRow, VisibleDiff, WorkflowDeny, WorkflowGate, WorkflowGraph, WorkflowNode,
};

#[cfg(test)]
mod tests;
