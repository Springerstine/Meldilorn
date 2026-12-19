// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In-process harness runs. No socket. No weight download.

use std::sync::atomic::{AtomicUsize, Ordering};

use meldi_core::LoopDepthAudit;
use meldi_core::{
    passing_answer, run_bench, tool_suite, BenchError, BenchInput, BenchSample, BenchSamplePort,
    ClientError, LocalKind, LocalTarget, LoopDepth, LoopDepthStatus, NANBEIGE_43, RSS_GATE_BYTES,
    SPARK_X26,
};

struct Stub {
    calls: AtomicUsize,
    valid: bool,
    unsupported: bool,
}

impl BenchSamplePort for Stub {
    fn sample(&self, target: &LocalTarget<'_>) -> Result<BenchSample, ClientError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.unsupported || target.loop_depth.is_some() {
            return Err(ClientError::LoopDepthUnsupported);
        }
        let text = if self.valid {
            let case = tool_suite()
                .iter()
                .find(|case| case.prompt == target.prompt)
                .expect("suite prompt");
            passing_answer(case)
        } else {
            "{".to_string()
        };
        Ok(BenchSample {
            text,
            completion_tokens: 4,
            ttft_ms: 6,
            loop_depth_status: LoopDepthStatus::RuntimeDefault,
        })
    }
}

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
fn an_in_process_stub_passes_the_gate() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: true,
        unsupported: false,
    };
    let summary = run_bench(&port, &input(RSS_GATE_BYTES, None)).expect("run");
    assert!(summary.gate_pass);
    assert_eq!(summary.tool_pass, summary.tool_total);
    assert_eq!(summary.loop_depth_status, LoopDepthAudit::RuntimeDefault);
    assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
    let shown = format!("{summary}");
    for case in tool_suite() {
        assert!(!shown.contains(case.prompt));
    }
    assert!(!shown.contains("alpha-path"));
    assert!(!shown.contains("notes/today.md"));
    assert!(!shown.contains("notes/work"));
    assert!(!shown.contains("notes/plan.md"));
    assert!(!shown.contains("roadmap"));
}

#[test]
fn an_in_process_stub_rejects_zero_rss() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: true,
        unsupported: false,
    };
    let err = run_bench(&port, &input(0, None)).expect_err("zero");
    assert_eq!(err, BenchError::RssGate);
    assert_eq!(port.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn an_in_process_stub_fails_the_gate_above_sixteen_gib() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: true,
        unsupported: false,
    };
    let err = run_bench(&port, &input(RSS_GATE_BYTES + 1, None)).expect_err("rss");
    assert_eq!(err, BenchError::RssGate);
    assert_eq!(port.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn an_in_process_stub_rejects_invalid_tool_json() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: false,
        unsupported: false,
    };
    let summary = run_bench(&port, &input(1024, None)).expect("run");
    assert!(!summary.gate_pass);
    assert_eq!(summary.tool_pass, 0);
    assert_eq!(
        summary.tool_total,
        u32::try_from(tool_suite().len()).unwrap()
    );
}

#[test]
fn an_in_process_stub_records_loop_depth_unsupported() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: true,
        unsupported: true,
    };
    let depth = LoopDepth::new(2).expect("depth");
    let summary = run_bench(&port, &input(1024, Some(depth))).expect("run");
    assert!(!summary.gate_pass);
    assert_eq!(summary.loop_depth_status, LoopDepthAudit::Unsupported);
    assert_eq!(summary.loop_depth, Some(depth));
    assert_eq!(port.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn an_in_process_stub_accepts_the_spark_candidate() {
    let port = Stub {
        calls: AtomicUsize::new(0),
        valid: true,
        unsupported: false,
    };
    let mut request = input(1024, None);
    request.model_id = SPARK_X26;
    let summary = run_bench(&port, &request).expect("spark");
    assert_eq!(summary.model_id, SPARK_X26);
    assert!(summary.gate_pass);
    assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
}
