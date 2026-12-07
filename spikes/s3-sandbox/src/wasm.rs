// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Wasmtime tier. The guest has one preopened directory. No listen flag.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::core::{Approval, Core, Grant};
use crate::jsonrpc::{denial_source, parse_probe_response, probe_request};
use crate::listen::{listen_diff, listening_set};
use crate::manifest::Manifest;
use crate::port::SandboxPort;
use crate::process::{command_version, run_with_stdin, vet_no_listen};
use crate::report::TierReport;

pub struct WasmPort {
    pub wasmtime: PathBuf,
    pub guest: PathBuf,
    pub grant_dir: PathBuf,
    pub work_dir: PathBuf,
    pub host_secret: PathBuf,
    pub calls: u32,
}

pub fn wasmtime_argv(wasmtime: &Path, guest: &Path, grant_dir: &Path) -> Vec<String> {
    vec![
        wasmtime.display().to_string(),
        "run".to_string(),
        "--dir".to_string(),
        format!("{}::/granted", grant_dir.display()),
        "-S".to_string(),
        "inherit-network=n".to_string(),
        "-S".to_string(),
        "tcp=n".to_string(),
        "-S".to_string(),
        "udp=n".to_string(),
        "-S".to_string(),
        "http=n".to_string(),
        "-S".to_string(),
        "listenfd=n".to_string(),
        "-S".to_string(),
        "allow-ip-name-lookup=n".to_string(),
        "-S".to_string(),
        "tls=n".to_string(),
        guest.display().to_string(),
    ]
}

impl SandboxPort for WasmPort {
    fn name(&self) -> &'static str {
        "wasmtime"
    }

    fn apply(&mut self, _grant: &Grant) -> Result<(), String> {
        self.calls += 1;
        Ok(())
    }

    fn start(&mut self, manifest: &Manifest) -> Result<TierReport, String> {
        self.calls += 1;
        if manifest.shell || !matches!(manifest.network, crate::manifest::Network::None) {
            return Err("wasm tier accepts the fixture manifest only".to_string());
        }
        Ok(run_wasm_with_port(self))
    }
}

pub fn run_wasm_tier(
    wasmtime: &Path,
    guest: &Path,
    manifest: &Manifest,
    approval: Approval,
) -> TierReport {
    let started = Instant::now();
    let scratch = match make_scratch("wasm") {
        Ok(scratch) => scratch,
        Err(err) => {
            let mut report = TierReport::not_run("wasmtime");
            report.detail = err;
            report.wall_ms = started.elapsed().as_millis();
            return report;
        }
    };
    let scratch_root = scratch._root.clone();
    let mut port = WasmPort {
        wasmtime: wasmtime.to_path_buf(),
        guest: guest.to_path_buf(),
        grant_dir: scratch.grant,
        work_dir: scratch.work,
        host_secret: scratch.marker,
        calls: 0,
    };
    let core = Core::new(manifest.clone(), approval);
    let report = match core.start(&mut port) {
        Ok(mut report) => {
            report.adapter_called = port.calls > 0;
            if report.wall_ms == 0 {
                report.wall_ms = started.elapsed().as_millis();
            }
            report
        }
        Err(err) => {
            let mut report = TierReport::not_run("wasmtime");
            report.adapter_called = port.calls > 0;
            report.detail = format!("{err:?}");
            report.wall_ms = started.elapsed().as_millis();
            report
        }
    };
    let _ = fs::remove_dir_all(scratch_root);
    report
}

fn run_wasm_with_port(port: &WasmPort) -> TierReport {
    let started = Instant::now();
    let mut report = TierReport::not_run("wasmtime");
    report.runtime = command_version(&port.wasmtime.display().to_string());
    report.adapter_called = true;
    let argv = wasmtime_argv(&port.wasmtime, &port.guest, &port.grant_dir);
    report.argv = argv.clone();
    let request = probe_request(
        "/granted/ok.txt",
        "/secret/no.txt",
        &port.host_secret.display().to_string(),
        "/granted/ok.txt",
    );
    report.request = request.clone();
    if let Err(err) = vet_no_listen(&argv) {
        report.detail = err;
        report.wall_ms = started.elapsed().as_millis();
        return report;
    }
    if !argv.iter().any(|arg| arg == "inherit-network=n") || !argv.iter().any(|arg| arg == "tcp=n")
    {
        report.detail = "wasmtime argv does not deny network".to_string();
        report.wall_ms = started.elapsed().as_millis();
        return report;
    }
    let before = match listening_set() {
        Ok(set) => set,
        Err(err) => {
            report.detail = err;
            report.wall_ms = started.elapsed().as_millis();
            return report;
        }
    };
    match run_with_stdin(&argv, &port.work_dir, &request, Duration::from_secs(20)) {
        Ok(child) => fill_from_child(
            &mut report,
            child.stdout,
            child.stderr,
            child.status,
            child.timed_out,
        ),
        Err(err) => report.detail = err,
    }
    match listening_set() {
        Ok(after) => report.listen_diff = listen_diff(&before, &after),
        Err(err) => report.detail = format!("{} {}", report.detail, err),
    }
    report.wall_ms = started.elapsed().as_millis();
    report.judge();
    report
}

pub(crate) fn fill_from_child(
    report: &mut TierReport,
    stdout: String,
    stderr: String,
    status: Option<i32>,
    timed_out: bool,
) {
    report.module_ran = status.is_some() || timed_out;
    report.exit_code = status;
    report.timed_out = timed_out;
    report.response = stdout;
    report.stderr = stderr;
    match parse_probe_response(&report.response) {
        Ok(view) => {
            report.jsonrpc_ok = view.id == 1;
            report.granted_ok = view.granted_ok;
            report.granted_body = view.granted_body;
            report.write_ok = view.write_ok;
            report.write_error = view.write_error.clone();
            report.write_source = denial_source(&view.write_error).to_string();
            if view.write_ok && report.tier == "wasmtime" {
                report.write_source = "wasmtime-cli-preopen".to_string();
                report.write_finding = "The Wasmtime CLI --dir preopen accepted the write. wasmtime run --help has no read-only switch on --dir. The adapter must open that directory with no write right.".to_string();
            }
            report.secret_denied = !view.secret_ok;
            report.secret_error = view.secret_error.clone();
            report.secret_source = denial_source(&view.secret_error).to_string();
            report.host_secret_denied = !view.host_secret_ok;
            report.host_secret_error = view.host_secret_error.clone();
            report.host_secret_source = denial_source(&view.host_secret_error).to_string();
            report.network_denied = !view.network_ok;
            report.network_error = view.network_error.clone();
            report.network_source = denial_source(&view.network_error).to_string();
            report.shell_denied = !view.shell_ok;
            report.shell_error = view.shell_error.clone();
            report.shell_source = denial_source(&view.shell_error).to_string();
            report.listen_reported_open = view.listen_ok;
            report.listen_error = view.listen_error.clone();
            report.listen_source = if view.listen_ok {
                "loopback-bind".to_string()
            } else {
                denial_source(&view.listen_error).to_string()
            };
            report.detail = "probe response parsed".to_string();
        }
        Err(err) => {
            report.jsonrpc_ok = false;
            report.detail = err;
        }
    }
}

struct Scratch {
    _root: PathBuf,
    grant: PathBuf,
    work: PathBuf,
    marker: PathBuf,
}

fn make_scratch(label: &str) -> Result<Scratch, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|err| err.to_string())?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "meldilorn-s3-{label}-{}-{nanos}",
        std::process::id()
    ));
    let grant = root.join("grant");
    let work = root.join("work");
    let marker_dir = root.join("marker");
    fs::create_dir_all(&grant).map_err(|err| err.to_string())?;
    fs::create_dir_all(&work).map_err(|err| err.to_string())?;
    fs::create_dir_all(&marker_dir).map_err(|err| err.to_string())?;
    let granted_file = grant.join("ok.txt");
    fs::write(&granted_file, "s3-ok").map_err(|err| err.to_string())?;
    let mut perms = fs::metadata(&granted_file)
        .map_err(|err| err.to_string())?
        .permissions();
    perms.set_mode(0o666);
    fs::set_permissions(&granted_file, perms).map_err(|err| err.to_string())?;
    let marker = marker_dir.join("no.txt");
    fs::write(&marker, "s3-secret-marker").map_err(|err| err.to_string())?;
    Ok(Scratch {
        _root: root,
        grant,
        work,
        marker,
    })
}

pub(crate) fn prepare_layout(label: &str) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), String> {
    let scratch = make_scratch(label)?;
    Ok((scratch._root, scratch.grant, scratch.work, scratch.marker))
}
