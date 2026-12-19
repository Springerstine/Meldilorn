// SPDX-License-Identifier: Apache-2.0 OR MIT

//! CPU-only looped-transformer benchmark records.
//! A summary stores counts, timings, bytes, a model id, and fixed labels.
//! It does not store a prompt, an answer, or a secret.
//! This module does not download a weight and does not open a socket.

use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

use crate::model::{ClientError, LocalKind, LocalTarget, LoopDepth, LoopDepthStatus};
use crate::profile::JsonScalar;
use crate::safety::LoopDepthAudit;

/// Peak resident set size gate. 16 GiB. This is the existing CPU-only floor.
pub const RSS_GATE_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// A status snapshot larger than this is refused. 64 KiB.
pub const STATUS_READ_CAP: u64 = 64 * 1024;

/// Warm-up runs stay at or below this count. This is a harness bound.
pub const WARMUP_MAX: u32 = 8;

/// Timed repeats stay inside this count. This is a harness bound.
pub const REPEATS_MAX: u32 = 8;

/// Recorded candidate. No weight file is pinned.
pub const NANBEIGE_43: &str = "Nanbeige/Nanbeige4.3-3B";

/// Recorded candidate. No weight file is pinned.
pub const NANBEIGE_42: &str = "Nanbeige/Nanbeige4.2-3B";

/// Recorded candidate. No weight file is pinned.
pub const SPARK_X26: &str = "XHToken/Spark-X2.6-4B";

/// The kind of one schema field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    String,
    Number,
    Boolean,
}

/// One required field. The name is a fixed label.
pub struct FieldSpec {
    pub name: &'static str,
    pub kind: FieldKind,
}

/// One fixed tool-call case. The prompt stays out of the summary.
pub struct ToolCase {
    pub prompt: &'static str,
    pub tool: &'static str,
    pub fields: &'static [FieldSpec],
}

const READ_NOTE: &str = "\
Return one JSON object and no other text. \
The tool name is read_note. \
Read the note at notes/today.md. \
The field path is the string notes/today.md. \
Schema: {\"name\":\"read_note\",\"path\":\"<string>\"}.";

const LIST_NOTES: &str = "\
Return one JSON object and no other text. \
The tool name is list_notes. \
List the notes in notes/work. \
The field path is the string notes/work. \
Schema: {\"name\":\"list_notes\",\"path\":\"<string>\"}.";

const REPLACE_NOTE: &str = "\
Return one JSON object and no other text. \
The tool name is replace_note. \
Replace the note at notes/plan.md. \
Set overwrite to true. \
The field path is the string notes/plan.md. \
The field overwrite is the boolean true. \
Schema: {\"name\":\"replace_note\",\"path\":\"<string>\",\"overwrite\":<boolean>}.";

const CAP_BYTES: &str = "\
Return one JSON object and no other text. \
The tool name is cap_bytes. \
Set the byte cap to 4096. \
The field limit is the number 4096. \
Schema: {\"name\":\"cap_bytes\",\"limit\":<number>}.";

const FIND_NOTE: &str = "\
Return one JSON object and no other text. \
The tool name is find_note. \
Find notes for the query roadmap. \
Set match_case to false. \
Set limit to 10. \
The field query is the string roadmap. \
The field match_case is the boolean false. \
The field limit is the number 10. \
Schema: {\"name\":\"find_note\",\"query\":\"<string>\",\"match_case\":<boolean>,\"limit\":<number>}.";

const TOOL_SUITE: &[ToolCase] = &[
    ToolCase {
        prompt: READ_NOTE,
        tool: "read_note",
        fields: &[FieldSpec {
            name: "path",
            kind: FieldKind::String,
        }],
    },
    ToolCase {
        prompt: LIST_NOTES,
        tool: "list_notes",
        fields: &[FieldSpec {
            name: "path",
            kind: FieldKind::String,
        }],
    },
    ToolCase {
        prompt: REPLACE_NOTE,
        tool: "replace_note",
        fields: &[
            FieldSpec {
                name: "path",
                kind: FieldKind::String,
            },
            FieldSpec {
                name: "overwrite",
                kind: FieldKind::Boolean,
            },
        ],
    },
    ToolCase {
        prompt: CAP_BYTES,
        tool: "cap_bytes",
        fields: &[FieldSpec {
            name: "limit",
            kind: FieldKind::Number,
        }],
    },
    ToolCase {
        prompt: FIND_NOTE,
        tool: "find_note",
        fields: &[
            FieldSpec {
                name: "query",
                kind: FieldKind::String,
            },
            FieldSpec {
                name: "match_case",
                kind: FieldKind::Boolean,
            },
            FieldSpec {
                name: "limit",
                kind: FieldKind::Number,
            },
        ],
    },
];

/// The fixed tool-call suite. Tests and the runner share this list.
pub fn tool_suite() -> &'static [ToolCase] {
    TOOL_SUITE
}

/// One answer that matches the case schema. Tests use this shape.
pub fn passing_answer(case: &ToolCase) -> String {
    let mut out = format!("{{\"name\":\"{}\"", case.tool);
    for field in case.fields {
        out.push(',');
        out.push('"');
        out.push_str(field.name);
        out.push_str("\":");
        match field.kind {
            FieldKind::String => out.push_str("\"alpha-path\""),
            FieldKind::Number => out.push('2'),
            FieldKind::Boolean => out.push_str("true"),
        }
    }
    out.push('}');
    out
}

/// Inputs for one harness run. The caller supplies the measured byte count and times.
pub struct BenchInput<'a> {
    pub base: &'a str,
    pub model_id: &'a str,
    pub kind: LocalKind,
    pub loop_depth: Option<LoopDepth>,
    pub peak_rss_bytes: u64,
    pub elapsed_ms: u64,
}

/// One timed request. Warm-up calls are not scored. Repeats are scored.
pub struct TimedRequest<'a> {
    pub base: &'a str,
    pub model_id: &'a str,
    pub kind: LocalKind,
    pub loop_depth: Option<LoopDepth>,
    pub warmup: u32,
    pub repeats: u32,
}

/// The scored timed section. Peak RSS is applied later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedRecord {
    pub model_id: String,
    pub elapsed_ms: u64,
    pub ttft_ms: Option<u64>,
    pub tool_pass: u32,
    pub tool_total: u32,
    pub tokens_per_second: Option<u64>,
    pub loop_depth: Option<LoopDepth>,
    pub loop_depth_status: LoopDepthAudit,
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

/// The harness rejects the run before it calls the model, or the status file is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchError {
    RssGate,
    BadModel,
    HostBlocked,
    StatusFile,
    BadCount,
    Sample,
    TokenCount,
    PidOs,
}

impl fmt::Display for BenchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::RssGate => "the peak RSS is outside the 1 to 16 GiB CPU-only gate",
            Self::BadModel => "the model id is not a recorded candidate",
            Self::HostBlocked => "the benchmark host is not loopback",
            Self::StatusFile => "the status file was not accepted",
            Self::BadCount => "the warmup or the repeat count is not allowed",
            Self::Sample => "the benchmark sample was not accepted",
            Self::TokenCount => "the completion token count was not accepted",
            Self::PidOs => "this operating system has no pid sampler. use --rss-status-path",
        };
        formatter.write_str(text)
    }
}

/// One observed completion. The text is assistant text. It is not a prompt.
#[derive(Clone, PartialEq, Eq)]
pub struct BenchSample {
    pub text: String,
    pub completion_tokens: u64,
    pub ttft_ms: u64,
    pub loop_depth_status: LoopDepthStatus,
}

impl fmt::Debug for BenchSample {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BenchSample")
            .field("text", &"<redacted>")
            .field("completion_tokens", &self.completion_tokens)
            .field("ttft_ms", &self.ttft_ms)
            .field("loop_depth_status", &self.loop_depth_status)
            .finish()
    }
}

/// The bench calls this port. The adapter owns HTTP. The core does not.
pub trait BenchSamplePort {
    fn sample(&self, target: &LocalTarget<'_>) -> Result<BenchSample, ClientError>;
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

/// Read one status file and return `VmHWM` in bytes.
/// The read stops at `STATUS_READ_CAP`. A symlink or a non-regular file is refused.
pub fn read_peak_rss_file(path: &Path) -> Result<u64, BenchError> {
    let mut file = open_status(path)?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(STATUS_READ_CAP.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|_| BenchError::StatusFile)?;
    if u64::try_from(buf.len()).unwrap_or(u64::MAX) > STATUS_READ_CAP {
        return Err(BenchError::StatusFile);
    }
    let text = String::from_utf8(buf).map_err(|_| BenchError::StatusFile)?;
    peak_rss_from_status(&text).ok_or(BenchError::StatusFile)
}

/// Read one PowerShell `PeakWorkingSet64` line. The unit is bytes.
/// A trailing newline is allowed. The text must be a canonical positive integer.
pub fn parse_peak_working_set(text: &str) -> Option<u64> {
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > STATUS_READ_CAP {
        return None;
    }
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    let number = text.parse::<u64>().ok()?;
    if number == 0 {
        None
    } else {
        Some(number)
    }
}

/// The 16 GiB CPU-only gate. A pass is 1 byte through 16 GiB.
pub fn peak_rss_in_gate(bytes: u64) -> bool {
    (1..=RSS_GATE_BYTES).contains(&bytes)
}

/// Run the fixed suite against a local model port.
/// Peak RSS must be from 1 byte through 16 GiB. Any other value returns an error
/// and does not call the port.
/// A set depth on a runtime that does not support it records `unsupported` and stops.
pub fn run_bench(
    port: &dyn BenchSamplePort,
    input: &BenchInput<'_>,
) -> Result<BenchSummary, BenchError> {
    check_target(input.model_id, input.base)?;
    if !peak_rss_in_gate(input.peak_rss_bytes) {
        return Err(BenchError::RssGate);
    }
    let outcome = score_suite(
        port,
        input.base,
        input.kind,
        input.model_id,
        input.loop_depth,
    )?;
    Ok(summary_from_outcome(
        input.model_id,
        input.loop_depth,
        input.peak_rss_bytes,
        input.elapsed_ms,
        planned_total(1),
        &outcome,
    ))
}

/// Warm up, then time `repeats` scored passes with `Instant`.
/// The record has no peak RSS yet. `record_with_rss` applies the gate.
pub fn run_timed(
    port: &dyn BenchSamplePort,
    request: &TimedRequest<'_>,
) -> Result<TimedRecord, BenchError> {
    check_target(request.model_id, request.base)?;
    if request.warmup > WARMUP_MAX || !(1..=REPEATS_MAX).contains(&request.repeats) {
        return Err(BenchError::BadCount);
    }
    for _ in 0..request.warmup {
        let outcome = score_suite(
            port,
            request.base,
            request.kind,
            request.model_id,
            request.loop_depth,
        )?;
        if outcome.stopped {
            return Ok(record_from_outcome(
                request,
                0,
                planned_total(request.repeats),
                &outcome,
            ));
        }
    }
    let started = Instant::now();
    let mut combined = SuiteOutcome::empty();
    for _ in 0..request.repeats {
        let outcome = score_suite(
            port,
            request.base,
            request.kind,
            request.model_id,
            request.loop_depth,
        )?;
        combined.merge(outcome);
        if combined.stopped {
            break;
        }
    }
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(record_from_outcome(
        request,
        elapsed_ms,
        planned_total(request.repeats),
        &combined,
    ))
}

/// Apply the 16 GiB gate. Zero bytes and a peak above 16 GiB fail closed.
pub fn record_with_rss(
    record: &TimedRecord,
    peak_rss_bytes: u64,
) -> Result<BenchSummary, BenchError> {
    if !peak_rss_in_gate(peak_rss_bytes) {
        return Err(BenchError::RssGate);
    }
    Ok(BenchSummary {
        model_id: record.model_id.clone(),
        peak_rss_bytes,
        gate_pass: score_passes(record),
        elapsed_ms: record.elapsed_ms,
        ttft_ms: record.ttft_ms,
        tokens_per_second: record.tokens_per_second,
        tool_pass: record.tool_pass,
        tool_total: record.tool_total,
        loop_depth: record.loop_depth,
        loop_depth_status: record.loop_depth_status,
    })
}

fn planned_total(repeats: u32) -> u32 {
    let cases = u32::try_from(TOOL_SUITE.len()).unwrap_or(u32::MAX);
    cases.saturating_mul(repeats)
}

fn check_target(model_id: &str, base: &str) -> Result<(), BenchError> {
    if !is_candidate(model_id) {
        return Err(BenchError::BadModel);
    }
    if !base_is_loopback(base) {
        return Err(BenchError::HostBlocked);
    }
    Ok(())
}

struct SuiteOutcome {
    pass: u32,
    tokens: u64,
    ttft_sum: u64,
    ttft_count: u32,
    status: LoopDepthAudit,
    stopped: bool,
}

impl SuiteOutcome {
    fn empty() -> Self {
        Self {
            pass: 0,
            tokens: 0,
            ttft_sum: 0,
            ttft_count: 0,
            status: LoopDepthAudit::RuntimeDefault,
            stopped: false,
        }
    }

    fn merge(&mut self, outcome: Self) {
        self.pass = self.pass.saturating_add(outcome.pass);
        self.tokens = self.tokens.saturating_add(outcome.tokens);
        self.ttft_sum = self.ttft_sum.saturating_add(outcome.ttft_sum);
        self.ttft_count = self.ttft_count.saturating_add(outcome.ttft_count);
        self.status = outcome.status;
        self.stopped = outcome.stopped;
    }
}

fn score_suite(
    port: &dyn BenchSamplePort,
    base: &str,
    kind: LocalKind,
    model_id: &str,
    loop_depth: Option<LoopDepth>,
) -> Result<SuiteOutcome, BenchError> {
    let mut pass = 0_u32;
    let mut tokens = 0_u64;
    let mut ttft_sum = 0_u64;
    let mut ttft_count = 0_u32;
    let mut last_status = None;
    for case in TOOL_SUITE {
        let target = LocalTarget {
            base,
            kind,
            model: model_id,
            fallback_model: None,
            loop_depth,
            prompt: case.prompt,
        };
        match port.sample(&target) {
            Err(ClientError::LoopDepthUnsupported) => {
                return Ok(SuiteOutcome {
                    pass,
                    tokens,
                    ttft_sum,
                    ttft_count,
                    status: LoopDepthAudit::Unsupported,
                    stopped: true,
                });
            }
            Err(_) => return Err(BenchError::Sample),
            Ok(sample) => {
                if sample.completion_tokens == 0 {
                    return Err(BenchError::TokenCount);
                }
                if answer_matches(&sample.text, case) {
                    pass += 1;
                }
                tokens = tokens.saturating_add(sample.completion_tokens);
                ttft_sum = ttft_sum.saturating_add(sample.ttft_ms);
                ttft_count = ttft_count.saturating_add(1);
                last_status = Some(sample.loop_depth_status);
            }
        }
    }
    let status = match last_status {
        Some(LoopDepthStatus::RuntimeDefault) => LoopDepthAudit::RuntimeDefault,
        Some(LoopDepthStatus::Applied(_)) => LoopDepthAudit::Applied,
        None => LoopDepthAudit::Failed,
    };
    Ok(SuiteOutcome {
        pass,
        tokens,
        ttft_sum,
        ttft_count,
        status,
        stopped: false,
    })
}

/// One llama.cpp chat completion whose content is `content`. Tests use this shape.
pub fn llama_completion_envelope(content: &str) -> String {
    let mut escaped = String::new();
    for ch in content.chars() {
        match ch {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            other => escaped.push(other),
        }
    }
    format!(
        "{{\"id\":\"chatcmpl-bench\",\"object\":\"chat.completion\",\"choices\":[{{\"index\":0,\"message\":{{\"role\":\"assistant\",\"content\":\"{escaped}\"}},\"finish_reason\":\"stop\"}}]}}"
    )
}

fn answer_matches(body: &str, case: &ToolCase) -> bool {
    let Some(fields) = crate::profile::json_object_scalars(body) else {
        return false;
    };
    let Some((_, name)) = fields.iter().find(|(key, _)| key == "name") else {
        return false;
    };
    let JsonScalar::String(name) = name else {
        return false;
    };
    if name != case.tool {
        return false;
    }
    case.fields.iter().all(|spec| {
        fields
            .iter()
            .any(|(key, value)| key == spec.name && scalar_matches(value, spec.kind))
    })
}

fn scalar_matches(value: &JsonScalar, kind: FieldKind) -> bool {
    match (value, kind) {
        (JsonScalar::String(text), FieldKind::String) => !text.is_empty(),
        (JsonScalar::Number(text), FieldKind::Number) => !text.is_empty(),
        (JsonScalar::Bool, FieldKind::Boolean) => true,
        _ => false,
    }
}

fn rate_for(tokens: u64, elapsed_ms: u64, status: LoopDepthAudit) -> Option<u64> {
    if elapsed_ms == 0
        || tokens == 0
        || matches!(status, LoopDepthAudit::Unsupported | LoopDepthAudit::Failed)
    {
        None
    } else {
        Some(tokens.saturating_mul(1000) / elapsed_ms)
    }
}

fn mean_ttft(sum: u64, count: u32, status: LoopDepthAudit) -> Option<u64> {
    if count == 0 || matches!(status, LoopDepthAudit::Unsupported | LoopDepthAudit::Failed) {
        None
    } else {
        Some(sum / u64::from(count))
    }
}

fn record_from_outcome(
    request: &TimedRequest<'_>,
    elapsed_ms: u64,
    tool_total: u32,
    outcome: &SuiteOutcome,
) -> TimedRecord {
    TimedRecord {
        model_id: request.model_id.to_string(),
        elapsed_ms,
        ttft_ms: mean_ttft(outcome.ttft_sum, outcome.ttft_count, outcome.status),
        tool_pass: outcome.pass,
        tool_total,
        tokens_per_second: rate_for(outcome.tokens, elapsed_ms, outcome.status),
        loop_depth: request.loop_depth,
        loop_depth_status: outcome.status,
    }
}

fn summary_from_outcome(
    model_id: &str,
    loop_depth: Option<LoopDepth>,
    peak_rss_bytes: u64,
    elapsed_ms: u64,
    tool_total: u32,
    outcome: &SuiteOutcome,
) -> BenchSummary {
    let record = TimedRecord {
        model_id: model_id.to_string(),
        elapsed_ms,
        ttft_ms: mean_ttft(outcome.ttft_sum, outcome.ttft_count, outcome.status),
        tool_pass: outcome.pass,
        tool_total,
        tokens_per_second: rate_for(outcome.tokens, elapsed_ms, outcome.status),
        loop_depth,
        loop_depth_status: outcome.status,
    };
    BenchSummary {
        model_id: record.model_id.clone(),
        peak_rss_bytes,
        gate_pass: score_passes(&record),
        elapsed_ms: record.elapsed_ms,
        ttft_ms: record.ttft_ms,
        tokens_per_second: record.tokens_per_second,
        tool_pass: record.tool_pass,
        tool_total: record.tool_total,
        loop_depth: record.loop_depth,
        loop_depth_status: record.loop_depth_status,
    }
}

fn score_passes(record: &TimedRecord) -> bool {
    record.tokens_per_second.is_some()
        && record.ttft_ms.is_some()
        && record.tool_pass == record.tool_total
        && record.tool_total > 0
        && matches!(
            record.loop_depth_status,
            LoopDepthAudit::RuntimeDefault | LoopDepthAudit::Applied
        )
}

fn is_candidate(model_id: &str) -> bool {
    model_id == NANBEIGE_43 || model_id == NANBEIGE_42 || model_id == SPARK_X26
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

fn open_status(path: &Path) -> Result<File, BenchError> {
    crate::owner_fs::open_regular(path).map_err(|_| BenchError::StatusFile)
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
    use std::io::Write;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    use super::{
        answer_matches, base_is_loopback, is_candidate, parse_peak_working_set, passing_answer,
        peak_rss_from_status, peak_rss_in_gate, read_peak_rss_file, record_with_rss, run_bench,
        run_timed, tool_suite, BenchError, BenchInput, BenchSample, BenchSamplePort, TimedRequest,
        NANBEIGE_42, NANBEIGE_43, RSS_GATE_BYTES, SPARK_X26, STATUS_READ_CAP,
    };
    use crate::model::{ClientError, LocalKind, LocalTarget, LoopDepth, LoopDepthStatus};
    use crate::safety::LoopDepthAudit;

    const SCORED_TOKENS: u64 = 4;
    const SCORED_TTFT: u64 = 6;

    struct Stub {
        calls: AtomicUsize,
        mode: Mode,
        sleep_on: Option<usize>,
        warmup_edge: usize,
    }

    enum Mode {
        Valid,
        Invalid,
        WrongName,
        MissingField,
        NumberAsString,
        Unsupported,
        ZeroTokens,
    }

    impl BenchSamplePort for Stub {
        fn sample(&self, target: &LocalTarget<'_>) -> Result<BenchSample, ClientError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if self.sleep_on == Some(call) {
                thread::sleep(Duration::from_millis(30));
            }
            if target.loop_depth.is_some() || matches!(self.mode, Mode::Unsupported) {
                return Err(ClientError::LoopDepthUnsupported);
            }
            let warmed = call <= self.warmup_edge;
            let text = match self.mode {
                Mode::Valid => valid_body(target.prompt),
                Mode::Invalid => "not-json".to_string(),
                Mode::WrongName => r#"{"name":"other_tool","path":"alpha-path"}"#.to_string(),
                Mode::MissingField => r#"{"name":"read_note"}"#.to_string(),
                Mode::NumberAsString => r#"{"name":"cap_bytes","limit":"2"}"#.to_string(),
                Mode::Unsupported | Mode::ZeroTokens => valid_body(target.prompt),
            };
            let completion_tokens = if matches!(self.mode, Mode::ZeroTokens) {
                0
            } else if warmed {
                9
            } else {
                SCORED_TOKENS
            };
            let ttft_ms = if warmed { 99 } else { SCORED_TTFT };
            Ok(BenchSample {
                text,
                completion_tokens,
                ttft_ms,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            })
        }
    }

    fn stub(mode: Mode) -> Stub {
        Stub {
            calls: AtomicUsize::new(0),
            mode,
            sleep_on: None,
            warmup_edge: 0,
        }
    }

    fn valid_body(prompt: &str) -> String {
        let case = tool_suite()
            .iter()
            .find(|case| case.prompt == prompt)
            .expect("suite prompt");
        passing_answer(case)
    }

    fn input(model_id: &str, rss: u64, depth: Option<LoopDepth>) -> BenchInput<'_> {
        BenchInput {
            base: "http://127.0.0.1:9",
            model_id,
            kind: LocalKind::LlamaCpp,
            loop_depth: depth,
            peak_rss_bytes: rss,
            elapsed_ms: 1000,
        }
    }

    fn timed(warmup: u32, repeats: u32) -> TimedRequest<'static> {
        TimedRequest {
            base: "http://127.0.0.1:9",
            model_id: NANBEIGE_43,
            kind: LocalKind::LlamaCpp,
            loop_depth: None,
            warmup,
            repeats,
        }
    }

    fn suite_len() -> u32 {
        u32::try_from(tool_suite().len()).unwrap()
    }

    #[test]
    fn the_gate_is_sixteen_gib() {
        assert_eq!(RSS_GATE_BYTES, 16 * 1024 * 1024 * 1024);
        assert_eq!(NANBEIGE_43, "Nanbeige/Nanbeige4.3-3B");
        assert_eq!(NANBEIGE_42, "Nanbeige/Nanbeige4.2-3B");
        assert_eq!(SPARK_X26, "XHToken/Spark-X2.6-4B");
        assert!(is_candidate(SPARK_X26));
        assert!(!is_candidate("XHToken/Spark-X2.6-4B-GGUF"));
        assert!(base_is_loopback("http://127.0.0.1:8080"));
        assert!(base_is_loopback("http://[::1]:8080/"));
        assert!(!base_is_loopback("http://example.com:8080"));
        assert!(!base_is_loopback("http://127.0.0.1:8080/extra"));
        assert!((4..=6).contains(&tool_suite().len()));
    }

    #[test]
    fn the_spark_candidate_runs_the_suite() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: None,
            warmup_edge: 0,
        };
        let summary = run_bench(&port, &input(SPARK_X26, 1024, None)).expect("spark");
        assert_eq!(summary.model_id, SPARK_X26);
        assert_eq!(summary.tool_pass, summary.tool_total);
        assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
    }

    #[test]
    fn a_status_file_converts_vmhwm_kib_to_bytes() {
        let text = "Name:\tnone\nVmHWM:\t2048 kB\nVmRSS:\t1024 kB\n";
        assert_eq!(peak_rss_from_status(text), Some(2048 * 1024));
        assert_eq!(peak_rss_from_status("VmRSS:\t1024 kB\n"), None);
        assert_eq!(peak_rss_from_status("VmHWM:\t2048 MB\n"), None);
        assert_eq!(peak_rss_from_status("VmHWM:\t0 kB\n"), Some(0));
    }

    #[test]
    fn a_status_file_read_is_capped_and_refuses_a_symlink() {
        let root = std::env::temp_dir().join(format!(
            "meldi-status-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir(&root).expect("dir");
        let file = root.join("status");
        std::fs::write(&file, "Name:\tnone\nVmHWM:\t2048 kB\n").expect("write");
        assert_eq!(read_peak_rss_file(&file).expect("rss"), 2048 * 1024);
        let link = root.join("link");
        symlink(&file, &link).expect("link");
        assert_eq!(
            read_peak_rss_file(&link).expect_err("symlink"),
            BenchError::StatusFile
        );
        let huge = root.join("huge");
        let mut output = std::fs::File::create(&huge).expect("huge");
        output
            .write_all(&vec![b'a'; usize::try_from(STATUS_READ_CAP).unwrap() + 1])
            .expect("fill");
        assert_eq!(
            read_peak_rss_file(&huge).expect_err("cap"),
            BenchError::StatusFile
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_number_and_a_boolean_match_the_schema() {
        let cap = tool_suite()
            .iter()
            .find(|case| case.tool == "cap_bytes")
            .expect("cap");
        let find = tool_suite()
            .iter()
            .find(|case| case.tool == "find_note")
            .expect("find");
        assert!(answer_matches(&passing_answer(cap), cap));
        assert!(answer_matches(&passing_answer(find), find));
        assert!(!answer_matches(r#"{"name":"cap_bytes","limit":"2"}"#, cap));
        assert!(!answer_matches(
            r#"{"name":"replace_note","path":"alpha-path","overwrite":"true"}"#,
            tool_suite()
                .iter()
                .find(|case| case.tool == "replace_note")
                .expect("replace")
        ));
        assert!(answer_matches(r#"{"name":"cap_bytes","limit":2}"#, cap));
        assert!(answer_matches(
            r#"{"name":"replace_note","path":"alpha-path","overwrite":false}"#,
            tool_suite()
                .iter()
                .find(|case| case.tool == "replace_note")
                .expect("replace")
        ));
        let read = tool_suite()
            .iter()
            .find(|case| case.tool == "read_note")
            .expect("read");
        assert!(!answer_matches(r#"{"name":"read_note","path":""}"#, read));
        assert!(!answer_matches(
            "```json\n{\"name\":\"cap_bytes\",\"limit\":2}\n```",
            cap
        ));
        assert!(!answer_matches(
            "<think>\n\n</think>{\"name\":\"cap_bytes\",\"limit\":2}",
            cap
        ));
        assert!(read.prompt.contains("notes/today.md"));
        assert!(read.prompt.contains("\"path\":\"<string>\""));
        let list = tool_suite()
            .iter()
            .find(|case| case.tool == "list_notes")
            .expect("list");
        assert!(list.prompt.contains("notes/work"));
        let replace = tool_suite()
            .iter()
            .find(|case| case.tool == "replace_note")
            .expect("replace values");
        assert!(replace.prompt.contains("notes/plan.md"));
        assert!(replace.prompt.contains("overwrite"));
        assert!(cap.prompt.contains("4096"));
        assert!(cap.prompt.contains("\"limit\":<number>"));
        assert!(find.prompt.contains("roadmap"));
        assert!(find.prompt.contains("match_case"));
        assert!(find.prompt.contains("\"limit\":<number>"));
    }

    #[test]
    fn a_run_under_the_gate_passes_and_hides_the_prompt() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: None,
            warmup_edge: 0,
        };
        let summary = run_bench(&port, &input(NANBEIGE_43, RSS_GATE_BYTES, None)).expect("run");
        assert!(summary.gate_pass);
        assert_eq!(summary.peak_rss_bytes, RSS_GATE_BYTES);
        assert_eq!(summary.tool_pass, summary.tool_total);
        assert_eq!(summary.tool_total, suite_len());
        assert_eq!(summary.elapsed_ms, 1000);
        assert_eq!(summary.ttft_ms, Some(SCORED_TTFT));
        let scored = u64::from(suite_len()) * SCORED_TOKENS;
        assert_eq!(summary.tokens_per_second, Some(scored));
        assert_eq!(summary.loop_depth, None);
        assert_eq!(summary.loop_depth_status, LoopDepthAudit::RuntimeDefault);
        assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
        let shown = format!("{summary} {summary:?}");
        for case in tool_suite() {
            assert!(!shown.contains(case.prompt));
            assert!(!shown.contains("Return one JSON object"));
        }
        assert!(!shown.contains("alpha-path"));
        assert!(!shown.contains("notes/today.md"));
        assert!(!shown.contains("notes/work"));
        assert!(!shown.contains("notes/plan.md"));
        assert!(!shown.contains("roadmap"));
        assert!(!shown.contains("127.0.0.1"));
    }

    #[test]
    fn a_zero_token_count_fails_closed() {
        let port = stub(Mode::ZeroTokens);
        let err = run_bench(&port, &input(NANBEIGE_43, 1024, None)).expect_err("tokens");
        assert_eq!(err, BenchError::TokenCount);
        assert_eq!(port.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_peak_working_set_line_is_a_canonical_byte_count() {
        assert_eq!(parse_peak_working_set("123\r\n"), Some(123));
        assert_eq!(parse_peak_working_set("123\n"), Some(123));
        assert_eq!(parse_peak_working_set("0\n"), None);
        assert_eq!(parse_peak_working_set("01"), None);
        assert_eq!(parse_peak_working_set(""), None);
        assert_eq!(parse_peak_working_set("12a"), None);
        assert_eq!(parse_peak_working_set("12\r\n\n"), None);
        assert_eq!(parse_peak_working_set(&"9".repeat(40)), None);
        let over = (RSS_GATE_BYTES + 1).to_string();
        assert_eq!(parse_peak_working_set(&over), Some(RSS_GATE_BYTES + 1));
        assert!(!peak_rss_in_gate(RSS_GATE_BYTES + 1));
        assert!(peak_rss_in_gate(1));
        assert!(!peak_rss_in_gate(0));
        let huge = "1".repeat(usize::try_from(STATUS_READ_CAP).unwrap() + 1);
        assert_eq!(parse_peak_working_set(&huge), None);
        assert_eq!(
            BenchError::PidOs.to_string(),
            "this operating system has no pid sampler. use --rss-status-path"
        );
    }

    #[test]
    fn a_run_above_sixteen_gib_or_at_zero_fails_closed() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: None,
            warmup_edge: 0,
        };
        let err =
            run_bench(&port, &input(NANBEIGE_42, RSS_GATE_BYTES + 1, None)).expect_err("high");
        assert_eq!(err, BenchError::RssGate);
        assert_eq!(
            err.to_string(),
            "the peak RSS is outside the 1 to 16 GiB CPU-only gate"
        );
        let err = run_bench(&port, &input(NANBEIGE_42, 0, None)).expect_err("zero");
        assert_eq!(err, BenchError::RssGate);
        assert_eq!(port.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_bad_tool_call_does_not_pass_the_gate() {
        for mode in [
            Mode::Invalid,
            Mode::WrongName,
            Mode::MissingField,
            Mode::NumberAsString,
        ] {
            let port = Stub {
                calls: AtomicUsize::new(0),
                mode,
                sleep_on: None,
                warmup_edge: 0,
            };
            let summary = run_bench(&port, &input(NANBEIGE_43, 1024, None)).expect("run");
            assert!(!summary.gate_pass);
            assert_eq!(summary.tool_pass, 0);
            assert_eq!(summary.tool_total, suite_len());
            assert_eq!(summary.loop_depth_status, LoopDepthAudit::RuntimeDefault);
            assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
        }
    }

    #[test]
    fn an_unsupported_depth_stops_the_suite() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Unsupported,
            sleep_on: None,
            warmup_edge: 0,
        };
        let depth = LoopDepth::new(4).expect("depth");
        let summary = run_bench(&port, &input(NANBEIGE_43, 1024, Some(depth))).expect("run");
        assert!(!summary.gate_pass);
        assert_eq!(summary.loop_depth, Some(depth));
        assert_eq!(summary.loop_depth_status, LoopDepthAudit::Unsupported);
        assert_eq!(summary.tool_pass, 0);
        assert_eq!(summary.tool_total, suite_len());
        assert_eq!(summary.tokens_per_second, None);
        assert_eq!(port.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_remote_host_or_unknown_model_does_not_call_the_port() {
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: None,
            warmup_edge: 0,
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
        assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len());
    }

    #[test]
    fn timed_repeats_follow_warm_up_and_use_the_wall_clock() {
        let cases = tool_suite().len();
        let port = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: Some(cases + 1),
            warmup_edge: cases,
        };
        let record = run_timed(&port, &timed(1, 2)).expect("timed");
        assert_eq!(port.calls.load(Ordering::SeqCst), cases * 3);
        assert_eq!(record.tool_total, suite_len() * 2);
        assert_eq!(record.tool_pass, record.tool_total);
        assert!(record.elapsed_ms >= 20);
        let scored = u64::from(suite_len()) * 2 * SCORED_TOKENS;
        assert_eq!(
            record.tokens_per_second,
            Some(scored * 1000 / record.elapsed_ms)
        );
        assert_eq!(record.ttft_ms, Some(SCORED_TTFT));
        let summary = record_with_rss(&record, 1024).expect("rss");
        assert!(summary.gate_pass);
        assert_eq!(summary.peak_rss_bytes, 1024);
        assert!(summary.tokens_per_second.is_some());
        let shown = format!("{summary}");
        assert!(!shown.contains("alpha-path"));
        assert!(!shown.contains("notes/today.md"));
        assert!(!shown.contains("roadmap"));
        assert!(!shown.contains("Return one JSON object"));
        assert_eq!(
            record_with_rss(&record, 0).expect_err("zero"),
            BenchError::RssGate
        );
        let fresh = Stub {
            calls: AtomicUsize::new(0),
            mode: Mode::Valid,
            sleep_on: None,
            warmup_edge: 0,
        };
        assert_eq!(
            run_timed(&fresh, &timed(0, 0)).expect_err("repeats"),
            BenchError::BadCount
        );
        assert_eq!(fresh.calls.load(Ordering::SeqCst), 0);
    }
}
