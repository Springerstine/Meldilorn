// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Container Lean batch runner. ADR-0024 accepts C1.
//! One check runs `lake env lean Candidate.lean`. There is no REPL.
//! Check-time network fails closed. The timeout uses the documented 30 second
//! ceiling because the measurement spike did not run.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use meldi_core::{refuse_check_network, BatchOutput, LeanBatchRunner, ProofError, LAKE_PROGRAM};

use crate::KILL_SECS_CEILING;

/// Spawns one Lean batch command inside the math container.
pub struct ContainerLeanBatchRunner {
    timeout: Duration,
}

impl ContainerLeanBatchRunner {
    /// Use the documented 30 second ceiling. The spike did not measure Lean.
    pub fn new() -> Self {
        Self {
            timeout: Duration::from_secs(KILL_SECS_CEILING),
        }
    }
}

impl Default for ContainerLeanBatchRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl LeanBatchRunner for ContainerLeanBatchRunner {
    fn run_batch(
        &mut self,
        argv: &[String],
        work_dir: &Path,
        network_enabled: bool,
    ) -> Result<BatchOutput, ProofError> {
        refuse_check_network(network_enabled)?;
        if argv_is_repl(argv) {
            return Err(ProofError::NotProved);
        }
        if argv.is_empty() {
            return Err(ProofError::NotProved);
        }
        let mut child = Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(work_dir)
            .env_remove("http_proxy")
            .env_remove("https_proxy")
            .env_remove("HTTP_PROXY")
            .env_remove("HTTPS_PROXY")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| ProofError::NotProved)?;

        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut stdout = String::new();
                    let mut stderr = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        let _ = out.read_to_string(&mut stdout);
                    }
                    if let Some(mut err) = child.stderr.take() {
                        let _ = err.read_to_string(&mut stderr);
                    }
                    return Ok(BatchOutput {
                        exit_status: status.code().unwrap_or(1),
                        stdout,
                        stderr,
                        timed_out: false,
                        out_of_memory: false,
                    });
                }
                Ok(None) => {
                    if start.elapsed() >= self.timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Ok(BatchOutput {
                            exit_status: 124,
                            stdout: String::new(),
                            stderr: "timeout".to_string(),
                            timed_out: true,
                            out_of_memory: false,
                        });
                    }
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => return Err(ProofError::NotProved),
            }
        }
    }
}

fn argv_is_repl(argv: &[String]) -> bool {
    if argv.iter().any(|arg| arg.eq_ignore_ascii_case("repl")) {
        return true;
    }
    let Some(program) = argv.first() else {
        return true;
    };
    let name = Path::new(program)
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or(program);
    name != LAKE_PROGRAM && name != "comparator"
}

#[cfg(test)]
mod tests {
    use super::*;
    use meldi_core::{lean_batch_argv, CANDIDATE_FILE};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn work(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "meldi-math-run-{tag}-{}-{}",
            std::process::id(),
            tag.len()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn network_at_check_fails_closed() {
        let mut runner = ContainerLeanBatchRunner::new();
        let err = runner
            .run_batch(&lean_batch_argv(CANDIDATE_FILE), Path::new("."), true)
            .expect_err("network");
        assert_eq!(err, ProofError::NetworkAtCheck);
    }

    #[test]
    fn repl_argv_fails_closed() {
        let mut runner = ContainerLeanBatchRunner::new();
        let argv = vec!["lake".to_string(), "repl".to_string()];
        let err = runner
            .run_batch(&argv, Path::new("."), false)
            .expect_err("repl");
        assert_eq!(err, ProofError::NotProved);
    }

    #[test]
    fn fake_lake_batch_runs_without_a_repl() {
        let dir = work("lake");
        let lake = dir.join("lake");
        fs::write(
            &lake,
            "#!/bin/sh\n# SPDX-License-Identifier: Apache-2.0 OR MIT\necho 'ok'\nexit 0\n",
        )
        .expect("write");
        let mut perm = fs::metadata(&lake).expect("meta").permissions();
        perm.set_mode(0o755);
        fs::set_permissions(&lake, perm).expect("chmod");
        let mut runner = ContainerLeanBatchRunner::new();
        let argv = vec![
            lake.to_string_lossy().into_owned(),
            "env".to_string(),
            "lean".to_string(),
            CANDIDATE_FILE.to_string(),
        ];
        // The runner accepts `lake` as the program name. A path still runs.
        let out = runner.run_batch(&argv, &dir, false).expect("run");
        assert_eq!(out.exit_status, 0);
        assert!(!out.timed_out);
        let _ = fs::remove_dir_all(&dir);
    }
}
