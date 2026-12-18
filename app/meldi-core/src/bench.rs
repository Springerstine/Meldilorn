// SPDX-License-Identifier: Apache-2.0 OR MIT

//! CPU-only looped-transformer benchmark records.
//! A summary stores counts, timings, bytes, a model id, and fixed labels.
//! It does not store a prompt, an answer, or a secret.
//! This module does not download a weight and does not open a socket.

use std::fmt;

use crate::model::{
    ClientError, LocalKind, LocalModelPort, LocalTarget, LoopDepth, LoopDepthStatus,
};
use crate::safety::LoopDepthAudit;

/// Peak resident set size gate. 16 GiB. This is the existing CPU-only floor.
pub const RSS_GATE_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Recorded candidate. No weight file is pinned.
pub const NANBEIGE_43: &str = "Nanbeige/Nanbeige4.3-3B";

/// Recorded candidate. No weight file is pinned.
pub const NANBEIGE_42: &str = "Nanbeige/Nanbeige4.2-3B";

/// One fixed tool-call case. The prompt stays out of the summary.
pub struct ToolCase {
    pub prompt: &'static str,
    pub tool: &'static str,
    pub required: &'static [&'static str],
}

const TOOL_SUITE: &[ToolCase] = &[
    ToolCase {
        prompt: "tool-suite-read-file-v1",
        tool: "read_file",
        required: &["path"],
    },
    ToolCase {
        prompt: "tool-suite-list-dir-v1",
        tool: "list_dir",
        required: &["path"],
    },
];

/// The fixed tool-call suite. Tests and the runner share this list.
pub fn tool_suite() -> &'static [ToolCase] {
    TOOL_SUITE
}

/// Inputs for one harness run. The caller supplies the measured byte count and times.
pub struct BenchInput<'a> {
    pub base: &'a str,
    pub model_id: &'a str,
    pub kind: LocalKind,
    pub loop_depth: Option<LoopDepth>,
    pub peak_rss_bytes: u64,
    pub elapsed_ms: u64,
    pub ttft_ms: Option<u64>,
}

/// One benchmark record. The fields are counts, timings, bytes, and labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchSummary {
    pub model_id: String,
    pub peak_rss_bytes: u64,
    pub gate_pass: bool,
    pub elapsed_ms: u64,
    pub ttft_ms: Option<u64>,
    pub tokens_per_second: Option<u64>,
    pub tool_pass: u32,
    pub tool_total: u32,
    pub loop_depth: Option<LoopDepth>,
    pub loop_depth_status: LoopDepthAudit,
}

impl fmt::Display for BenchSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "model={} peak_rss_bytes={} gate_pass={} elapsed_ms={} ttft_ms={} tokens_per_second={} tool_pass={} tool_total={} loop_depth={} loop_depth_status={}",
            self.model_id,
            self.peak_rss_bytes,
            self.gate_pass,
            self.elapsed_ms,
            opt_u64(self.ttft_ms),
            opt_u64(self.tokens_per_second),
            self.tool_pass,
            self.tool_total,
            opt_depth(self.loop_depth),
            self.loop_depth_status.as_str(),
        )
    }
}

/// The harness rejects the run before it calls the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchError {
    RssGate,
    BadModel,
    HostBlocked,
}

impl fmt::Display for BenchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::RssGate => "the peak RSS is above the 16 GiB CPU-only gate",
            Self::BadModel => "the model id is not a recorded candidate",
            Self::HostBlocked => "the benchmark host is not loopback",
        };
        formatter.write_str(text)
    }
}

/// Read `VmHWM` from a `/proc/<pid>/status` snapshot. The unit in that file is KiB.
/// The result is bytes. A missing line or a different unit yields `None`.
pub fn peak_rss_from_status(text: &str) -> Option<u64> {
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("VmHWM:") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let number = parts.next()?.parse::<u64>().ok()?;
        if parts.next() != Some("kB") || parts.next().is_some() {
            return None;
        }
        return number.checked_mul(1024);
    }
    None
}

/// Run the fixed suite against a local model port.
/// A peak above 16 GiB returns an error and does not call the port.
/// A set depth on a runtime that does not support it records `unsupported` and stops.
pub fn run_bench(
    port: &dyn LocalModelPort,
    input: &BenchInput<'_>,
) -> Result<BenchSummary, BenchError> {
    if !is_candidate(input.model_id) {
        return Err(BenchError::BadModel);
    }
    if !base_is_loopback(input.base) {
        return Err(BenchError::HostBlocked);
    }
    if input.peak_rss_bytes > RSS_GATE_BYTES {
        return Err(BenchError::RssGate);
    }
    let mut tool_pass = 0_u32;
    let mut units = 0_u64;
    let mut port_failed = false;
    let mut last_status = None;
    for case in TOOL_SUITE {
        let target = LocalTarget {
            base: input.base,
            kind: input.kind,
            model: input.model_id,
            fallback_model: None,
            loop_depth: input.loop_depth,
            prompt: case.prompt,
        };
        match port.complete(&target) {
            Err(ClientError::LoopDepthUnsupported) => {
                return Ok(summary(input, tool_pass, None, LoopDepthAudit::Unsupported));
            }
            Err(_) => port_failed = true,
            Ok(answer) => {
                if tool_call_ok(&answer.text, case.tool, case.required) {
                    tool_pass += 1;
                    units += u64::try_from(answer.text.chars().count()).unwrap_or(u64::MAX);
                }
                last_status = Some(answer.loop_depth_status);
            }
        }
    }
    let status = if port_failed {
        LoopDepthAudit::Failed
    } else {
        match last_status {
            Some(LoopDepthStatus::RuntimeDefault) => LoopDepthAudit::RuntimeDefault,
            Some(LoopDepthStatus::Applied(_)) => LoopDepthAudit::Applied,
            None => LoopDepthAudit::Failed,
        }
    };
    let rate = if port_failed || input.elapsed_ms == 0 {
        None
    } else {
        Some(units.saturating_mul(1000) / input.elapsed_ms)
    };
    Ok(summary(input, tool_pass, rate, status))
}

fn summary(
    input: &BenchInput<'_>,
    tool_pass: u32,
    tokens_per_second: Option<u64>,
    loop_depth_status: LoopDepthAudit,
) -> BenchSummary {
    let tool_total = u32::try_from(TOOL_SUITE.len()).unwrap_or(u32::MAX);
    let gate_pass = tokens_per_second.is_some()
        && tool_pass == tool_total
        && tool_total > 0
        && matches!(
            loop_depth_status,
            LoopDepthAudit::RuntimeDefault | LoopDepthAudit::Applied
        );
    BenchSummary {
        model_id: input.model_id.to_string(),
        peak_rss_bytes: input.peak_rss_bytes,
        gate_pass,
        elapsed_ms: input.elapsed_ms,
        ttft_ms: input.ttft_ms,
        tokens_per_second,
        tool_pass,
        tool_total,
        loop_depth: input.loop_depth,
        loop_depth_status,
    }
}

fn is_candidate(model_id: &str) -> bool {
    model_id == NANBEIGE_43 || model_id == NANBEIGE_42
}

fn base_is_loopback(url: &str) -> bool {
    if url.contains('\\') || url.contains('@') || url.contains('?') || url.contains('#') {
        return false;
    }
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    let port = if let Some(rest) = rest.strip_prefix("127.0.0.1:") {
        rest
    } else if let Some(rest) = rest.strip_prefix("[::1]:") {
        rest
    } else {
        return false;
    };
    let port = port.strip_suffix('/').unwrap_or(port);
    if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if port.len() > 1 && port.starts_with('0') {
        return false;
    }
    matches!(port.parse::<u16>(), Ok(value) if value != 0)
}

fn tool_call_ok(body: &str, tool: &str, required: &[&str]) -> bool {
    let Some(fields) = crate::profile::json_string_map(body) else {
        return false;
    };
    let Some((_, name)) = fields.iter().find(|(key, _)| key == "name") else {
        return false;
    };
    if name != tool {
        return false;
    }
    required.iter().all(|key| {
        fields
            .iter()
            .any(|(field, value)| field == key && !value.is_empty())
    })
}

fn opt_u64(value: Option<u64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "none".to_string(),
    }
}

fn opt_depth(value: Option<LoopDepth>) -> String {
    match value {
        Some(depth) => depth.get().to_string(),
        None => "none".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{
        base_is_loopback, peak_rss_from_status, run_bench, tool_suite, BenchError, BenchInput,
        NANBEIGE_42, NANBEIGE_43, RSS_GATE_BYTES,
    };
    use crate::model::{
        ClientError, LocalAnswer, LocalKind, LocalModelPort, LocalTarget, LoopDepth,
        LoopDepthStatus,
    };
    use crate::safety::LoopDepthAudit;

    struct Stub {
        calls: AtomicUsize,
        mode: Mode,
    }

    enum Mode {
        Valid,
        Invalid,
        WrongName,
        MissingField,
        Unsupported,
    }

    impl LocalModelPort for Stub {
        fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if target.loop_depth.is_some() {
                return Err(ClientError::LoopDepthUnsupported);
            }
            let text = match self.mode {
                Mode::Valid => valid_body(target.prompt),
                Mode::Invalid => "not-json".to_string(),
                Mode::WrongName => r#"{"name":"other_tool","path":"item"}"#.to_string(),
                Mode::MissingField => r#"{"name":"read_file"}"#.to_string(),
                Mode::Unsupported => return Err(ClientError::LoopDepthUnsupported),
            };
            Ok(LocalAnswer {
                text,
                used_fallback: false,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            })
        }
    }

    fn valid_body(prompt: &str) -> String {
        let case = tool_suite()
            .iter()
            .find(|case| case.prompt == prompt)
            .expect("suite prompt");
        format!(
            "{{\"name\":\"{}\",\"{}\":\"item\"}}",
            case.tool, case.required[0]
        )
    }

    fn input(model_id: &str, rss: u64, depth: Option<LoopDepth>) -> BenchInput<'_> {
        BenchInput {
            base: "http://127.0.0.1:9",
            model_id,
            kind: LocalKind::LlamaCpp,
            loop_depth: depth,
            peak_rss_bytes: rss,
            elapsed_ms: 1000,
            ttft_ms: Some(5),
        }
    }

    #[test]
    fn the_gate_is_sixteen_gib() {
        assert_eq!(RSS_GATE_BYTES, 16 * 1024 * 1024 * 1024);
        assert_eq!(NANBEIGE_43, "Nanbeige/Nanbeige4.3-3B");
        assert_eq!(NANBEIGE_42, "Nanbeige/Nanbeige4.2-3B");
        assert!(base_is_loopback("http://127.0.0.1:8080"));
        assert!(base_is_loopback("http://[::1]:8080/"));
        assert!(!base_is_loopback("http://example.com:8080"));
        assert!(!base_is_loopback("http://127.0.0.1:8080/extra"));
    }

    #[test]
    fn a_status_file_converts_vmhwm_kib_to_bytes() {
        let text = "Name:\tnone\nVmHWM:\t2048 kB\nVmRSS:\t1024 kB\n";
        assert_eq!(peak_rss_from_status(text), Some(2048 * 1024));
        assert_eq!(peak_rss_from_status("VmRSS:\t1024 kB\n"), None);
        assert_eq!(peak_rss_from_status("VmHWM:\t2048 MB\n"), None);
    }

    #[test]
    fn a_run_under_the_gate_passes_and_hides_the_prompt() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
        };
        let summary = run_bench(&port, &input(NANBEIGE_43, RSS_GATE_BYTES, None)).expect("run");
        assert!(summary.gate_pass);
        assert_eq!(summary.peak_rss_bytes, RSS_GATE_BYTES);
        assert_eq!(summary.tool_pass, summary.tool_total);
        assert_eq!(summary.tool_total, 2);
        assert_eq!(summary.elapsed_ms, 1000);
        assert_eq!(summary.ttft_ms, Some(5));
        assert_eq!(summary.loop_depth, None);
        assert_eq!(summary.loop_depth_status, LoopDepthAudit::RuntimeDefault);
        assert_eq!(port.calls.load(Ordering::SeqCst), 2);
        let shown = format!("{summary} {summary:?}");
        for case in tool_suite() {
            assert!(!shown.contains(case.prompt));
        }
        assert!(!shown.contains("item"));
        assert!(!shown.contains("read_file"));
        assert!(!shown.contains("127.0.0.1"));
        assert!(summary.tokens_per_second.is_some());
    }

    #[test]
    fn a_run_above_sixteen_gib_fails_closed() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
        };
        let err =
            run_bench(&port, &input(NANBEIGE_42, RSS_GATE_BYTES + 1, None)).expect_err("gate");
        assert_eq!(err, BenchError::RssGate);
        assert_eq!(
            err.to_string(),
            "the peak RSS is above the 16 GiB CPU-only gate"
        );
        assert_eq!(port.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_bad_tool_call_does_not_pass_the_gate() {
        for mode in [Mode::Invalid, Mode::WrongName, Mode::MissingField] {
            let port = Stub {
                calls: AtomicUsize::new(0),
                mode,
            };
            let summary = run_bench(&port, &input(NANBEIGE_43, 1024, None)).expect("run");
            assert!(!summary.gate_pass);
            assert_eq!(summary.tool_pass, 0);
            assert_eq!(summary.tool_total, 2);
            assert_eq!(summary.loop_depth_status, LoopDepthAudit::RuntimeDefault);
            assert_eq!(port.calls.load(Ordering::SeqCst), 2);
        }
    }

    #[test]
    fn an_unsupported_depth_stops_the_suite() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Unsupported,
        };
        let depth = LoopDepth::new(4).expect("depth");
        let summary = run_bench(&port, &input(NANBEIGE_43, 1024, Some(depth))).expect("run");
        assert!(!summary.gate_pass);
        assert_eq!(summary.loop_depth, Some(depth));
        assert_eq!(summary.loop_depth_status, LoopDepthAudit::Unsupported);
        assert_eq!(summary.tool_pass, 0);
        assert_eq!(summary.tool_total, 2);
        assert_eq!(summary.tokens_per_second, None);
        assert_eq!(port.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_remote_host_or_unknown_model_does_not_call_the_port() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
        };
        let mut remote = input(NANBEIGE_43, 1024, None);
        remote.base = "http://example.com:9";
        assert_eq!(
            run_bench(&port, &remote).expect_err("host"),
            BenchError::HostBlocked
        );
        assert_eq!(
            run_bench(&port, &input("other/model", 1024, None)).expect_err("model"),
            BenchError::BadModel
        );
        let mut stopped = input(NANBEIGE_43, 1024, None);
        stopped.elapsed_ms = 0;
        let summary = run_bench(&port, &stopped).expect("clock");
        assert!(!summary.gate_pass);
        assert_eq!(summary.tokens_per_second, None);
        assert_eq!(port.calls.load(Ordering::SeqCst), 2);
    }
}
