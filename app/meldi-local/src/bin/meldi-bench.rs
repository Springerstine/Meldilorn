// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! CPU-only benchmark command.
//! It prints one redacted summary. It does not print a prompt or an answer.

use std::env;
#[cfg(target_os = "windows")]
use std::io::Read;
#[cfg(test)]
use std::path::Path;
use std::path::{Path as FsPath, PathBuf};
use std::process::ExitCode;
#[cfg(target_os = "windows")]
use std::process::{ChildStdout, Command, Stdio};
#[cfg(target_os = "windows")]
use std::sync::mpsc;
#[cfg(target_os = "windows")]
use std::thread;
use std::time::Duration;
#[cfg(target_os = "windows")]
use std::time::Instant;

#[cfg(target_os = "windows")]
use meldi_core::{parse_peak_working_set, STATUS_READ_CAP};
use meldi_core::{
    peak_rss_in_gate, read_peak_rss_file, record_with_rss, run_timed, BenchError, BenchSamplePort,
    BenchSummary, LocalKind, LoopDepth, TimedRequest, REPEATS_MAX, WARMUP_MAX,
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
    let client = match LocalClient::with_bench_timeout(Duration::from_secs(parsed.timeout_secs)) {
        Ok(client) => client,
        Err(_) => {
            eprintln!("the timeout is not allowed");
            return ExitCode::from(1);
        }
    };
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
enum PeakSource {
    File(PathBuf),
    Pid(u32),
}

#[derive(Debug)]
struct Parsed {
    model_id: String,
    base_url: String,
    loop_depth: Option<LoopDepth>,
    source: PeakSource,
    warmup: u32,
    repeats: u32,
    timeout_secs: u64,
}

fn usage() -> &'static str {
    "meldi-bench --model <candidate> --base-url http://127.0.0.1:<port> (--pid <pid> | --rss-status-path <file>) [--loop-depth <1-8>] [--warmup <0-8>] [--repeats <1-8>] [--timeout-secs <1-300>]"
}

fn drive(port: &dyn BenchSamplePort, parsed: &Parsed) -> Result<BenchSummary, BenchError> {
    let early = read_peak(&parsed.source)?;
    if !peak_rss_in_gate(early) {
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
    let rss = read_peak(&parsed.source)?;
    record_with_rss(&record, rss)
}

fn read_peak(source: &PeakSource) -> Result<u64, BenchError> {
    match source {
        PeakSource::File(path) => read_peak_rss_file(path),
        PeakSource::Pid(pid) => read_pid_peak(*pid),
    }
}

fn read_pid_peak(pid: u32) -> Result<u64, BenchError> {
    #[cfg(target_os = "linux")]
    {
        read_peak_rss_file(FsPath::new(&format!("/proc/{pid}/status")))
    }
    #[cfg(target_os = "windows")]
    {
        read_windows_peak(pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = pid;
        Err(BenchError::PidOs)
    }
}

#[cfg(target_os = "windows")]
fn read_capped_stdout(mut stdout: ChildStdout) -> Result<Vec<u8>, ()> {
    let mut buf = Vec::new();
    if stdout
        .take(STATUS_READ_CAP + 1)
        .read_to_end(&mut buf)
        .is_err()
    {
        return Err(());
    }
    if u64::try_from(buf.len()).unwrap_or(u64::MAX) > STATUS_READ_CAP {
        return Err(());
    }
    Ok(buf)
}

#[cfg(target_os = "windows")]
fn spawn_stdout_reader(stdout: ChildStdout) -> mpsc::Receiver<Result<Vec<u8>, ()>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(read_capped_stdout(stdout));
    });
    rx
}

#[cfg(target_os = "windows")]
fn stop_child(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(target_os = "windows")]
fn read_windows_peak(pid: u32) -> Result<u64, BenchError> {
    let root = env::var("SystemRoot").map_err(|_| BenchError::StatusFile)?;
    if !windows_root_ok(&root) {
        return Err(BenchError::StatusFile);
    }
    let exe = FsPath::new(&root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let meta = std::fs::symlink_metadata(&exe).map_err(|_| BenchError::StatusFile)?;
    if !meta.is_file() {
        return Err(BenchError::StatusFile);
    }
    let script = format!("(Get-Process -Id {pid} -ErrorAction Stop).PeakWorkingSet64");
    let mut child = Command::new(&exe)
        .arg("-NoLogo")
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-InputFormat")
        .arg("None")
        .arg("-Command")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| BenchError::StatusFile)?;
    let stdout = child.stdout.take().ok_or(BenchError::StatusFile)?;
    let rx = spawn_stdout_reader(stdout);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut early: Option<Result<Vec<u8>, ()>> = None;
    let status = loop {
        if early.is_none() {
            if let Ok(read) = rx.try_recv() {
                if read.is_err() {
                    stop_child(&mut child);
                    return Err(BenchError::StatusFile);
                }
                early = Some(read);
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                stop_child(&mut child);
                return Err(BenchError::StatusFile);
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => {
                stop_child(&mut child);
                return Err(BenchError::StatusFile);
            }
        }
    };
    if !status.success() {
        return Err(BenchError::StatusFile);
    }
    let buf = match early {
        Some(Ok(buf)) => buf,
        Some(Err(())) => {
            stop_child(&mut child);
            return Err(BenchError::StatusFile);
        }
        None => {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(Ok(buf)) => buf,
                _ => {
                    stop_child(&mut child);
                    return Err(BenchError::StatusFile);
                }
            }
        }
    };
    let text = String::from_utf8(buf).map_err(|_| BenchError::StatusFile)?;
    let bytes = parse_peak_working_set(&text).ok_or(BenchError::StatusFile)?;
    if !peak_rss_in_gate(bytes) {
        return Err(BenchError::RssGate);
    }
    Ok(bytes)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn windows_root_ok(root: &str) -> bool {
    if root.is_empty()
        || root.contains('"')
        || root.contains('\'')
        || root.contains('\n')
        || root.contains('\r')
        || root.contains("..")
    {
        return false;
    }
    let bytes = root.as_bytes();
    if bytes.starts_with(br"\\") || bytes.starts_with(b"//") {
        return false;
    }
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return false;
    }
    if bytes[2] != b'\\' && bytes[2] != b'/' {
        return false;
    }
    #[cfg(windows)]
    {
        disk_prefix_ok(root)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

#[cfg(windows)]
fn disk_prefix_ok(root: &str) -> bool {
    use std::path::{Component, Prefix};
    let mut parts = FsPath::new(root).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Prefix(prefix)), Some(Component::RootDir)) => {
            matches!(prefix.kind(), Prefix::Disk(_))
        }
        _ => false,
    }
}

fn parse_args(args: &[String]) -> Result<Parsed, &'static str> {
    let mut model = None;
    let mut base = None;
    let mut depth = None;
    let mut pid = None;
    let mut path = None;
    let mut warmup = 1_u32;
    let mut repeats = 1_u32;
    let mut timeout_secs = 60_u64;
    let mut saw_warmup = false;
    let mut saw_repeats = false;
    let mut saw_depth = false;
    let mut saw_timeout = false;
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
                | "--timeout-secs"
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
            "--timeout-secs" => {
                if saw_timeout {
                    return Err("a flag is repeated");
                }
                saw_timeout = true;
                timeout_secs = parse_timeout(value)?;
            }
            _ => return Err("the flag is not known"),
        }
    }
    let model_id = model.ok_or("the model id is missing")?;
    let base_url = base.ok_or("the base url is missing")?;
    let source = match (pid, path) {
        (Some(pid), None) => PeakSource::Pid(pid),
        (None, Some(path)) => PeakSource::File(path),
        _ => return Err("pass one of --pid or --rss-status-path"),
    };
    Ok(Parsed {
        model_id,
        base_url,
        loop_depth: depth,
        source,
        warmup,
        repeats,
        timeout_secs,
    })
}

fn parse_timeout(value: &str) -> Result<u64, &'static str> {
    if !canonical_digits(value) {
        return Err("the timeout is not allowed");
    }
    let seconds = value
        .parse::<u64>()
        .map_err(|_| "the timeout is not allowed")?;
    if (1..=300).contains(&seconds) {
        Ok(seconds)
    } else {
        Err("the timeout is not allowed")
    }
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
        passing_answer, tool_suite, BenchError, BenchSample, BenchSamplePort, ClientError,
        LocalTarget, LoopDepthStatus, NANBEIGE_43,
    };

    struct Stub {
        calls: AtomicUsize,
    }

    struct Rewrite {
        calls: AtomicUsize,
        path: std::path::PathBuf,
    }

    impl BenchSamplePort for Rewrite {
        fn sample(&self, target: &LocalTarget<'_>) -> Result<BenchSample, ClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::fs::write(&self.path, "Name:\tnone\nVmHWM:\t4096 kB\n").expect("rewrite");
            let case = tool_suite()
                .iter()
                .find(|case| case.prompt == target.prompt)
                .expect("case");
            Ok(BenchSample {
                text: passing_answer(case),
                completion_tokens: 4,
                ttft_ms: 6,
                loop_depth_status: LoopDepthStatus::RuntimeDefault,
            })
        }
    }

    impl BenchSamplePort for Stub {
        fn sample(&self, target: &LocalTarget<'_>) -> Result<BenchSample, ClientError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let case = tool_suite()
                .iter()
                .find(|case| case.prompt == target.prompt)
                .expect("case");
            Ok(BenchSample {
                text: passing_answer(case),
                completion_tokens: 4,
                ttft_ms: 6,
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
        assert!(text.contains("--timeout-secs"));
    }

    #[test]
    fn the_timeout_defaults_to_sixty_and_rejects_a_repeat() {
        let other = std::process::id().wrapping_add(1).max(1);
        let parsed = parse_args(&[
            "--model".into(),
            NANBEIGE_43.into(),
            "--base-url".into(),
            "http://127.0.0.1:9".into(),
            "--pid".into(),
            other.to_string(),
        ])
        .expect("default");
        assert_eq!(parsed.timeout_secs, 60);
        assert_eq!(
            parse_args(&[
                "--model".into(),
                NANBEIGE_43.into(),
                "--base-url".into(),
                "http://127.0.0.1:9".into(),
                "--pid".into(),
                other.to_string(),
                "--timeout-secs".into(),
                "301".into(),
            ])
            .expect_err("high"),
            "the timeout is not allowed"
        );
        assert_eq!(
            parse_args(&[
                "--model".into(),
                NANBEIGE_43.into(),
                "--base-url".into(),
                "http://127.0.0.1:9".into(),
                "--pid".into(),
                other.to_string(),
                "--timeout-secs".into(),
                "60".into(),
                "--timeout-secs".into(),
                "30".into(),
            ])
            .expect_err("repeat"),
            "a flag is repeated"
        );
    }

    #[test]
    fn a_windows_root_must_be_a_local_drive() {
        assert!(super::windows_root_ok(r"C:\Windows"));
        assert!(super::windows_root_ok("C:/Windows"));
        assert!(!super::windows_root_ok(r"\\server\share"));
        assert!(!super::windows_root_ok(r"\\.\C:"));
        assert!(!super::windows_root_ok(r"\\?\C:\Windows"));
        assert!(!super::windows_root_ok(r"C:Windows"));
        assert!(!super::windows_root_ok(r"C:\..\Windows"));
        assert!(!super::windows_root_ok("/Windows"));
        assert!(!super::windows_root_ok(""));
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
        match parsed.source {
            super::PeakSource::Pid(pid) => assert_eq!(pid, other),
            super::PeakSource::File(_) => panic!("pid"),
        }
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
        assert!(!shown.contains("notes/today.md"));
        assert!(!shown.contains("roadmap"));
        assert!(!shown.contains("Return one JSON object"));
        let zero = write_status(&root, 0);
        let mut zero_args = parsed;
        zero_args.source = super::PeakSource::File(zero);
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
