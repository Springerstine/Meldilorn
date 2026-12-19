// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The harness uses the local client. A set depth fails closed before HTTP.

use meldi_core::LoopDepthAudit;
use meldi_local::{
    run_bench, BenchError, BenchInput, LocalClient, LocalKind, LoopDepth, NANBEIGE_43,
    RSS_GATE_BYTES, SPARK_X26,
};

fn input(rss: u64, depth: Option<LoopDepth>) -> BenchInput<'static> {
    BenchInput {
        base: "http://127.0.0.1:9",
        model_id: NANBEIGE_43,
        kind: LocalKind::LlamaCpp,
        loop_depth: depth,
        peak_rss_bytes: rss,
        elapsed_ms: 1000,
    }
}

#[test]
fn the_local_client_records_unsupported_before_http() {
    let client = LocalClient::new();
    let depth = LoopDepth::new(4).expect("depth");
    let summary = run_bench(&client, &input(1024, Some(depth))).expect("run");
    assert!(!summary.gate_pass);
    assert_eq!(summary.loop_depth_status, LoopDepthAudit::Unsupported);
    assert_eq!(summary.loop_depth, Some(depth));
    assert!(!format!("{summary}").contains("Return one JSON object"));
}

#[test]
fn the_local_client_rejects_zero_rss_before_http() {
    let client = LocalClient::new();
    let err = run_bench(&client, &input(0, None)).expect_err("zero");
    assert_eq!(err, BenchError::RssGate);
}

#[test]
fn the_spark_candidate_is_recorded_before_http() {
    let client = LocalClient::new();
    let depth = LoopDepth::new(4).expect("depth");
    let mut request = input(1024, Some(depth));
    request.model_id = SPARK_X26;
    let summary = run_bench(&client, &request).expect("spark");
    assert_eq!(summary.model_id, SPARK_X26);
    assert_eq!(summary.loop_depth_status, LoopDepthAudit::Unsupported);
    assert!(!format!("{summary}").contains("Return one JSON object"));
}

#[test]
fn the_local_client_rejects_rss_above_the_gate_before_http() {
    let client = LocalClient::new();
    let err = run_bench(&client, &input(RSS_GATE_BYTES + 1, None)).expect_err("rss");
    assert_eq!(err, BenchError::RssGate);
}
