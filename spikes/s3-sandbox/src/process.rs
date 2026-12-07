// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Run a child process with one stdin payload. The child gets no listen flag
//! from this helper. The caller builds the argument list.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::report::cap_text;

pub struct ChildOut {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

pub fn command_version(program: &str) -> String {
    match Command::new(program).arg("--version").output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let err = String::from_utf8_lossy(&out.stderr);
            let line = text.lines().next().unwrap_or("").trim();
            if line.is_empty() {
                err.lines()
                    .next()
                    .unwrap_or("no version")
                    .trim()
                    .to_string()
            } else {
                line.to_string()
            }
        }
        Err(err) => format!("{program}: {err}"),
    }
}

pub fn vet_no_listen(args: &[String]) -> Result<(), String> {
    for arg in args {
        if arg == "-p" || arg == "-P" || arg == "--publish" || arg == "--expose" {
            return Err(format!("listen flag {arg}"));
        }
        let lower = arg.to_ascii_lowercase();
        if lower.contains("gdbstub")
            || lower.contains("tcplisten")
            || lower.contains("0.0.0.0")
            || lower.contains("network=host")
            || lower.contains("network=bridge")
        {
            return Err(format!("blocked arg {arg}"));
        }
    }
    Ok(())
}

pub fn run_with_stdin(
    argv: &[String],
    cwd: &Path,
    stdin_text: &str,
    timeout: Duration,
) -> Result<ChildOut, String> {
    if argv.is_empty() {
        return Err("empty argv".to_string());
    }
    vet_no_listen(argv)?;
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("{}: {err}", argv[0]))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "stdin pipe missing".to_string())?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "stdout pipe missing".to_string())?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| "stderr pipe missing".to_string())?;
    stdin
        .write_all(stdin_text.as_bytes())
        .map_err(|err| format!("stdin write: {err}"))?;
    drop(stdin);
    let stdout_thread = thread::spawn(move || read_pipe(&mut stdout));
    let stderr_thread = thread::spawn(move || read_pipe(&mut stderr));
    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if started.elapsed() > timeout => {
                timed_out = true;
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => return Err(format!("wait: {err}")),
        }
    };
    let stdout_text = match stdout_thread.join() {
        Ok(Ok(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        Ok(Err(err)) => format!("stdout read: {err}"),
        Err(_) => "stdout thread failed".to_string(),
    };
    let stderr_text = match stderr_thread.join() {
        Ok(Ok(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        Ok(Err(err)) => format!("stderr read: {err}"),
        Err(_) => "stderr thread failed".to_string(),
    };
    Ok(ChildOut {
        status,
        stdout: cap_text(stdout_text),
        stderr: cap_text(stderr_text),
        timed_out,
    })
}

fn read_pipe(pipe: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    pipe.read_to_end(&mut buf).map_err(|err| err.to_string())?;
    Ok(buf)
}
