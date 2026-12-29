// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 stdio loop for the math module.
//! `math.start` runs one goal. `math.model` goes to the host.
//! The module never holds a hosted key. Check time has no network.

use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use meldi_core::{
    encode_json_string, parse_line, request_id_text, request_math_start, request_method,
    response_id_text, response_result_text, run_proof_loop, HashChainProofLog, LeanBatchChecker,
    OwnerStopPort, ProofError, ProofLoopBudget, ProofLoopCall, ProofLoopStop, ProofModelPort,
    JSONRPC_LINE_MAX, MATH_MODEL_METHOD, MATH_START_METHOD, MODULE_TIMEOUT,
};

use crate::pins::load_pins;
use crate::runner::ContainerLeanBatchRunner;
use crate::store::SqliteProofStore;
use crate::KILL_SECS_CEILING;

/// Module name on the JSON-RPC host.
pub const MATH_MODULE_NAME: &str = "math";

/// One model wait. Matches the documented 30 second host read limit.
const MODEL_WAIT: Duration = MODULE_TIMEOUT;

/// Loop steps that fit one 30 second model wait and the 30 second kill cap.
/// The measurement spike did not run. This crate does not invent Lean times.
const LOOP_STEPS: u32 = 1;
const LOOP_REPEAT: u32 = 1;

/// One capped input line. Tests supply a cursor. Live serve uses a timed channel.
pub trait LineSource {
    fn read_line_timeout(&mut self, timeout: Duration) -> Result<String, ProofError>;
}

#[cfg(test)]
struct BufLineSource<'a, R: BufRead + ?Sized> {
    input: &'a mut R,
}

#[cfg(test)]
impl<R: BufRead + ?Sized> LineSource for BufLineSource<'_, R> {
    fn read_line_timeout(&mut self, _timeout: Duration) -> Result<String, ProofError> {
        read_capped_line(self.input)
    }
}

struct ChannelLineSource {
    rx: mpsc::Receiver<Result<String, ProofError>>,
}

impl LineSource for ChannelLineSource {
    fn read_line_timeout(&mut self, timeout: Duration) -> Result<String, ProofError> {
        match self.rx.recv_timeout(timeout) {
            Ok(line) => line,
            Err(_) => Err(ProofError::Timeout),
        }
    }
}

/// Serve newline-delimited JSON-RPC on stdin and stdout.
pub fn serve_stdio(work_dir: &Path, image_digest: &str) -> Result<(), ProofError> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut lines = stdin.lock();
        loop {
            match read_capped_line(&mut lines) {
                Ok(line) if line.is_empty() => {
                    let _ = tx.send(Ok(String::new()));
                    break;
                }
                other => {
                    if tx.send(other).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let mut input = ChannelLineSource { rx };
    let mut stdout = std::io::stdout();
    loop {
        let line = match input.read_line_timeout(Duration::from_secs(KILL_SECS_CEILING * 4)) {
            Ok(line) if line.is_empty() => return Ok(()),
            Ok(line) => line,
            Err(ProofError::Timeout) => return Err(ProofError::Timeout),
            Err(err) => return Err(err),
        };
        let reply = handle_line_with(&line, work_dir, image_digest, &mut input, &mut stdout)?;
        if !reply.is_empty() {
            stdout
                .write_all(reply.as_bytes())
                .map_err(|_| ProofError::NotProved)?;
            stdout.flush().map_err(|_| ProofError::NotProved)?;
        }
    }
}

/// Handle one request line. Tests call this without a live stdio pair.
#[cfg(test)]
pub fn handle_line(
    line: &str,
    work_dir: &Path,
    image_digest: &str,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<String, ProofError> {
    if line.len() > JSONRPC_LINE_MAX {
        return Err(ProofError::NotProved);
    }
    let mut source = BufLineSource { input };
    handle_line_with(line, work_dir, image_digest, &mut source, output)
}

fn handle_line_with(
    line: &str,
    work_dir: &Path,
    image_digest: &str,
    input: &mut dyn LineSource,
    output: &mut dyn Write,
) -> Result<String, ProofError> {
    parse_line(line).map_err(|_| ProofError::NotProved)?;
    let method = request_method(line).map_err(|_| ProofError::NotProved)?;
    let id = request_id_text(line)
        .map_err(|_| ProofError::NotProved)?
        .unwrap_or_else(|| "null".to_string());
    if method == MATH_START_METHOD {
        let (goal, published) = request_math_start(line).map_err(|_| ProofError::NotProved)?;
        let verdict = run_one_goal(work_dir, image_digest, &goal, published, input, output)
            .unwrap_or("NOT PROVED");
        return Ok(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{}}}\n",
            encode_json_string(verdict)
        ));
    }
    Ok(format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":{}}}}}\n",
        encode_json_string("Method not found")
    ))
}

fn run_one_goal(
    work_dir: &Path,
    image_digest: &str,
    goal: &str,
    published_or_relied_on: bool,
    input: &mut dyn LineSource,
    output: &mut dyn Write,
) -> Result<&'static str, ProofError> {
    let pins = load_pins(work_dir, image_digest).map_err(|_| ProofError::PinMismatch)?;
    let mut checker = LeanBatchChecker::with_runner(
        work_dir.to_path_buf(),
        pins.clone(),
        pins,
        published_or_relied_on,
        Box::new(ContainerLeanBatchRunner::new()),
    );
    let mut store = SqliteProofStore::open(work_dir)?;
    let mut log = HashChainProofLog::open(work_dir.join("log"))?;
    let mut model = HostModel {
        input,
        output,
        next_id: 1,
    };
    let owner = NeverStop;
    let budget = ProofLoopBudget {
        steps: Some(LOOP_STEPS),
        repeat_limit: Some(LOOP_REPEAT),
    };
    match run_proof_loop(ProofLoopCall {
        goal,
        budget,
        published_or_relied_on,
        checker: &mut checker,
        model: &mut model,
        store: &mut store,
        log: &mut log,
        owner: &owner,
    }) {
        Ok((ProofLoopStop::Proved, _)) => Ok("NOT PROVED"),
        Ok(_) => Ok("NOT PROVED"),
        Err(ProofError::Stub) => Ok("NOT PROVED"),
        Err(err) => Err(err),
    }
}

struct HostModel<'a> {
    input: &'a mut dyn LineSource,
    output: &'a mut dyn Write,
    next_id: u64,
}

impl ProofModelPort for HostModel<'_> {
    fn propose(&mut self, goal: &str, prior_errors: &str) -> Result<String, ProofError> {
        let prompt = format!("{goal}\n{prior_errors}");
        if prompt.len() > JSONRPC_LINE_MAX {
            return Err(ProofError::NotProved);
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let line = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{MATH_MODEL_METHOD}\",\"params\":{}}}\n",
            encode_json_string(&prompt)
        );
        if line.len() > JSONRPC_LINE_MAX {
            return Err(ProofError::NotProved);
        }
        self.output
            .write_all(line.as_bytes())
            .map_err(|_| ProofError::NotProved)?;
        self.output.flush().map_err(|_| ProofError::NotProved)?;
        let reply = self.input.read_line_timeout(MODEL_WAIT)?;
        if reply.len() > JSONRPC_LINE_MAX {
            return Err(ProofError::NotProved);
        }
        let reply_id = response_id_text(&reply).map_err(|_| ProofError::NotProved)?;
        if reply_id != id.to_string() {
            return Err(ProofError::NotProved);
        }
        response_result_text(&reply).map_err(|_| ProofError::NotProved)
    }
}

struct NeverStop;

impl OwnerStopPort for NeverStop {
    fn owner_stopped(&self) -> bool {
        false
    }
}

fn read_capped_line<R: BufRead + ?Sized>(reader: &mut R) -> Result<String, ProofError> {
    let mut buf = Vec::new();
    loop {
        let available = reader.fill_buf().map_err(|_| ProofError::NotProved)?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(String::new());
            }
            break;
        }
        if let Some(pos) = available.iter().position(|byte| *byte == b'\n') {
            if buf.len().saturating_add(pos) > JSONRPC_LINE_MAX {
                return Err(ProofError::NotProved);
            }
            buf.extend_from_slice(&available[..=pos]);
            reader.consume(pos + 1);
            break;
        }
        if buf.len().saturating_add(available.len()) > JSONRPC_LINE_MAX {
            return Err(ProofError::NotProved);
        }
        let take = available.len();
        buf.extend_from_slice(available);
        reader.consume(take);
    }
    String::from_utf8(buf).map_err(|_| ProofError::NotProved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn reply_for(line: &str) -> String {
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        handle_line(
            line,
            Path::new("/no/such/meldi-math-work"),
            "",
            &mut input,
            &mut output,
        )
        .expect("reply")
    }

    #[test]
    fn unknown_method_is_not_found() {
        let reply = reply_for("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n");
        assert!(reply.contains("Method not found"), "{reply}");
    }

    #[test]
    fn math_start_without_pins_is_not_proved() {
        let reply = reply_for(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"math.start\",\"params\":\"True\"}\n",
        );
        assert!(reply.contains("NOT PROVED"), "{reply}");
        assert!(!reply.contains("\"PROVED\""), "{reply}");
    }

    #[test]
    fn math_start_reads_published_from_the_request() {
        let reply = reply_for(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"math.start\",\"params\":{\"goal\":\"True\",\"published_or_relied_on\":true}}\n",
        );
        assert!(reply.contains("NOT PROVED"), "{reply}");
    }

    #[test]
    fn math_model_is_not_an_inbound_method() {
        let reply = reply_for(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"math.model\",\"params\":\"goal\"}\n",
        );
        assert!(reply.contains("Method not found"), "{reply}");
    }

    #[test]
    fn oversized_line_fails_before_parse() {
        let mut line =
            String::from("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"");
        line.push_str(&"a".repeat(JSONRPC_LINE_MAX));
        line.push_str("\"}\n");
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        let err = handle_line(
            &line,
            Path::new("/no/such/meldi-math-work"),
            "",
            &mut input,
            &mut output,
        )
        .expect_err("cap");
        assert_eq!(err, ProofError::NotProved);
    }
}
