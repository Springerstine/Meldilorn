// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! CPU-only benchmark command.
//! It prints one redacted summary. It does not print a prompt or an answer.

use std::env;
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use meldi_core::{
    read_peak_rss_file, record_with_rss, run_timed, BenchError, BenchSummary, LocalKind,
    LocalModelPort, LoopDepth, TimedRequest, REPEATS_MAX, RSS_GATE_BYTES, WARMUP_MAX,
};
use meldi_local::LocalClient;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help") {
        println!("{}", usage());
        return ExitCode::SUCCESS;
    }
    let parsed = match parse_args(&args) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(1);
        }
    };
    let client = LocalClient::new();
    match drive(&client, &parsed) {
        Ok(summary) => {
            println!("{summary}");
            if summary.gate_pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(1)
        }
    }
}

#[derive(Debug)]
struct Parsed {
    model_id: String,
    base_url: String,
    loop_depth: Option<LoopDepth>,
    status_path: PathBuf,
    warmup: u32,
    repeats: u32,
}

fn usage() -> &'static str {
    "meldi-bench --model <candidate> --base-url http://127.0.0.1:<port> (--pid <pid> | --rss-status-path <file>) [--loop-depth <1-8>] [--warmup <0-8>] [--repeats <1-8>]"
}

fn drive(port: &dyn LocalModelPort, parsed: &Parsed) -> Result<BenchSummary, BenchError> {
    let early = read_peak_rss_file(&parsed.status_path)?;
    if !rss_in_gate(early) {
        return Err(BenchError::RssGate);
    }
    let request = TimedRequest {
        base: &parsed.base_url,
        model_id: &parsed.model_id,
        kind: LocalKind::LlamaCpp,
        loop_depth: parsed.loop_depth,
        warmup: parsed.warmup,
        repeats: parsed.repeats,
    };
    let record = run_timed(port, &request)?;
    let rss = read_peak_rss_file(&parsed.status_path)?;
    record_with_rss(&record, rss)
}

fn rss_in_gate(bytes: u64) -> bool {
    (1..=RSS_GATE_BYTES).contains(&bytes)
}

fn parse_args(args: &[String]) -> Result<Parsed, &'static str> {
    let mut model = None;
    let mut base = None;
    let mut depth = None;
    let mut pid = None;
    let mut path = None;
    let mut warmup = 1_u32;
    let mut repeats = 1_u32;
    let mut saw_warmup = false;
    let mut saw_repeats = false;
    let mut saw_depth = false;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        index += 1;
        let needs_value = matches!(
            flag,
            "--model"
                | "--base-url"
                | "--loop-depth"
                | "--pid"
                | "--rss-status-path"
                | "--warmup"
                | "--repeats"
        );
        if !needs_value {
            return Err("the flag is not known");
        }
        let Some(value) = args.get(index).map(String::as_str) else {
            return Err("a flag is missing a value");
        };
        index += 1;
        match flag {
            "--model" => {
                if model.is_some() {
                    return Err("a flag is repeated");
                }
                model = Some(value.to_string());
            }
            "--base-url" => {
                if base.is_some() {
                    return Err("a flag is repeated");
                }
                base = Some(value.to_string());
            }
            "--loop-depth" => {
                if saw_depth {
                    return Err("a flag is repeated");
                }
                saw_depth = true;
                depth =
                    LoopDepth::parse_field(value).map_err(|_| "the loop depth is not allowed")?;
            }
            "--pid" => {
                if pid.is_some() {
                    return Err("a flag is repeated");
                }
                pid = Some(parse_pid(value)?);
            }
            "--rss-status-path" => {
                if path.is_some() {
                    return Err("a flag is repeated");
                }
                path = Some(PathBuf::from(value));
            }
            "--warmup" => {
                if saw_warmup {
                    return Err("a flag is repeated");
                }
                saw_warmup = true;
                warmup = parse_count(value, 0, WARMUP_MAX)?;
            }
            "--repeats" => {
                if saw_repeats {
                    return Err("a flag is repeated");
                }
                saw_repeats = true;
                repeats = parse_count(value, 1, REPEATS_MAX)?;
            }
            _ => return Err("the flag is not known"),
        }
    }
    let model_id = model.ok_or("the model id is missing")?;
    let base_url = base.ok_or("the base url is missing")?;
    let status_path = match (pid, path) {
        (Some(pid), None) => PathBuf::from(format!("/proc/{pid}/status")),
        (None, Some(path)) => path,
        _ => return Err("pass one of --pid or --rss-status-path"),
    };
    Ok(Parsed {
        model_id,
        base_url,
        loop_depth: depth,
        status_path,
        warmup,
        repeats,
    })
}

fn parse_pid(value: &str) -> Result<u32, &'static str> {
    if !canonical_digits(value) {
        return Err("the pid is not allowed");
    }
    let pid = value.parse::<u32>().map_err(|_| "the pid is not allowed")?;
    if pid == 0 || pid == std::process::id() {
        return Err("the pid is not allowed");
    }
    Ok(pid)
}

fn parse_count(value: &str, low: u32, high: u32) -> Result<u32, &'static str> {
    if !canonical_digits(value) {
        return Err("the warmup or the repeat count is not allowed");
    }
    let count = value
        .parse::<u32>()
        .map_err(|_| "the warmup or the repeat count is not allowed")?;
    if (low..=high).contains(&count) {
        Ok(count)
    } else {
        Err("the warmup or the repeat count is not allowed")
    }
}

fn canonical_digits(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && !(value.len() > 1 && value.starts_with('0'))
}

#[cfg(test)]
fn write_status(dir: &Path, kib: u64) -> PathBuf {
    let path = dir.join("status");
    let text = format!("Name:\tnone\nVmHWM:\t{kib} kB\n");
    std::fs::write(&path, text).expect("status");
    path
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{drive, parse_args, usage, write_status};
    use meldi_core::{
        llama_completion_envelope, passing_answer, tool_suite, BenchError, ClientError,
        LocalAnswer, LocalModelPort, LocalTarget, LoopDepthStatus, NANBEIGE_43,
    };

    struct Stub {
        calls: AtomicUsize,
    }

    struct Rewrite {
        calls: AtomicUsize,
        path: std::path::PathBuf,
    }

    impl LocalModelPort for Rewrite {
        fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::fs::write(&self.path, "Name:\tnone\nVmHWM:\t4096 kB\n").expect("rewrite");
            let case = tool_suite()
                .iter()
                .find(|case| case.prompt == target.prompt)
                .expect("case");
            Ok(LocalAnswer {
                text: llama_completion_envelope(&passing_answer(case)),
                used_fallback: false,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            })
        }
    }

    impl LocalModelPort for Stub {
        fn complete(&self, target: &LocalTarget<'_>) -> Result<LocalAnswer, ClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let case = tool_suite()
                .iter()
                .find(|case| case.prompt == target.prompt)
                .expect("case");
            Ok(LocalAnswer {
                text: llama_completion_envelope(&passing_answer(case)),
                used_fallback: false,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            })
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir(&root).expect("dir");
        root
    }

    #[test]
    fn the_usage_names_the_flags() {
        let text = usage();
        assert!(text.contains("meldi-bench"));
        assert!(text.contains("--model"));
        assert!(text.contains("--base-url"));
        assert!(text.contains("--pid"));
        assert!(text.contains("--rss-status-path"));
        assert!(text.contains("--loop-depth"));
        assert!(text.contains("--warmup"));
        assert!(text.contains("--repeats"));
    }

    #[test]
    fn flags_require_one_status_source() {
        let err = parse_args(&["--model".into(), NANBEIGE_43.into()]).expect_err("missing");
        assert_eq!(err, "the base url is missing");
        let both = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--pid".into(),
            "12".into(),
            "--rss-status-path".into(),
            "status".into(),
        ])
        .expect_err("both");
        assert_eq!(both, "pass one of --pid or --rss-status-path");
        let other = std::process::id().wrapping_add(1).max(1);
        let parsed = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--pid".into(),
            other.to_string(),
            "--warmup".into(),
            "0".into(),
            "--repeats".into(),
            "2".into(),
        ])
        .expect("pid");
        assert_eq!(
            parsed.status_path,
            std::path::PathBuf::from(format!("/proc/{other}/status"))
        );
        assert_eq!(parsed.warmup, 0);
        assert_eq!(parsed.repeats, 2);
        assert!(parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--pid".into(),
            "0".into(),
        ])
        .is_err());
        let own = std::process::id().to_string();
        assert_eq!(
            parse_args(&[
                "--model".into(),
                NANBEIGE_43.into(),
                "--base-url".into(),
                "http://127.0.0.1:9".into(),
                "--pid".into(),
                own,
            ])
            .expect_err("self"),
            "the pid is not allowed"
        );
        assert_eq!(
            parse_args(&[
                "--model".into(),
                NANBEIGE_43.into(),
                "--model".into(),
                NANBEIGE_43.into(),
                "--base-url".into(),
                "http://127.0.0.1:9".into(),
                "--pid".into(),
                other.to_string(),
            ])
            .expect_err("repeat"),
            "a flag is repeated"
        );
    }

    #[test]
    fn a_stub_run_prints_a_redacted_summary() {
        let root = scratch("meldi-bench");
        let status = write_status(&root, 1024);
        let parsed = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--rss-status-path".into(),
            status.to_string_lossy().into_owned(),
            "--warmup".into(),
            "1".into(),
            "--repeats".into(),
            "1".into(),
        ])
        .expect("args");
        let port = Stub {
            calls: AtomicUsize::new(0),
        };
        let summary = drive(&port, &parsed).expect("drive");
        assert_eq!(port.calls.load(Ordering::SeqCst), tool_suite().len() * 2);
        assert_eq!(summary.tool_pass, summary.tool_total);
        assert_eq!(summary.peak_rss_bytes, 1024 * 1024);
        let shown = summary.to_string();
        assert!(!shown.contains("alpha-path"));
        assert!(!shown.contains("Return one JSON object"));
        let zero = write_status(&root, 0);
        let mut zero_args = parsed;
        zero_args.status_path = zero;
        zero_args.warmup = 0;
        let calls = port.calls.load(Ordering::SeqCst);
        let err = drive(&port, &zero_args).expect_err("zero");
        assert_eq!(err, BenchError::RssGate);
        assert_eq!(port.calls.load(Ordering::SeqCst), calls);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_recorded_peak_is_the_sample_after_the_run() {
        let root = scratch("meldi-bench-reread");
        let status = write_status(&root, 1024);
        let parsed = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--rss-status-path".into(),
            status.to_string_lossy().into_owned(),
            "--warmup".into(),
            "0".into(),
            "--repeats".into(),
            "1".into(),
        ])
        .expect("args");
        let path = status.clone();
        let port = Rewrite {
            calls: AtomicUsize::new(0),
            path,
        };
        let summary = drive(&port, &parsed).expect("drive");
        assert!(port.calls.load(Ordering::SeqCst) > 0);
        assert_eq!(summary.peak_rss_bytes, 4096 * 1024);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_local_client_with_a_depth_does_not_open_http() {
        let root = scratch("meldi-bench-depth");
        let status = write_status(&root, 2048);
        let parsed = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--rss-status-path".into(),
            status.to_string_lossy().into_owned(),
            "--loop-depth".into(),
            "4".into(),
            "--warmup".into(),
            "1".into(),
            "--repeats".into(),
            "2".into(),
        ])
        .expect("args");
        assert_eq!(parsed.loop_depth.expect("depth").get(), 4);
        let client = meldi_local::LocalClient::new();
        let summary = drive(&client, &parsed).expect("drive");
        assert!(!summary.gate_pass);
        assert_eq!(
            summary.loop_depth_status,
            meldi_core::LoopDepthAudit::Unsupported
        );
        assert!(!summary.to_string().contains("Return one JSON object"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
