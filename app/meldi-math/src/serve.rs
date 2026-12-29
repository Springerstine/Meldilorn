// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 stdio loop for the math module.
//! `math.start` runs one goal. `math.model` goes to the host.
//! The module never holds a hosted key. Check time has no network.

use std::io::{BufRead, Write};
use std::path::Path;

use meldi_core::{
    encode_json_string, parse_line, request_id_text, request_method, request_params_text,
    response_result_text, run_proof_loop, HashChainProofLog, LeanBatchChecker, OwnerStopPort,
    ProofError, ProofLimits, ProofLoopBudget, ProofLoopCall, ProofLoopStop, ProofModelPort,
    JSONRPC_LINE_MAX, MATH_MODEL_METHOD, MATH_START_METHOD,
};

use crate::pins::load_pins;
use crate::runner::ContainerLeanBatchRunner;
use crate::store::SqliteProofStore;

/// Module name on the JSON-RPC host.
pub const MATH_MODULE_NAME: &str = "math";

/// Serve newline-delimited JSON-RPC on stdin and stdout.
pub fn serve_stdio(work_dir: &Path, image_digest: &str) -> Result<(), ProofError> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut lines = stdin.lock();
    loop {
        let mut line = String::new();
        let n = lines
            .read_line(&mut line)
            .map_err(|_| ProofError::NotProved)?;
        if n == 0 {
            return Ok(());
        }
        if line.len() > JSONRPC_LINE_MAX {
            return Err(ProofError::NotProved);
        }
        let reply = handle_line(&line, work_dir, image_digest, &mut lines, &mut stdout)?;
        if !reply.is_empty() {
            stdout
                .write_all(reply.as_bytes())
                .map_err(|_| ProofError::NotProved)?;
            stdout.flush().map_err(|_| ProofError::NotProved)?;
        }
    }
}

/// Handle one request line. Tests call this without a live stdio pair.
pub fn handle_line(
    line: &str,
    work_dir: &Path,
    image_digest: &str,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<String, ProofError> {
    parse_line(line).map_err(|_| ProofError::NotProved)?;
    let method = request_method(line).map_err(|_| ProofError::NotProved)?;
    let id = request_id_text(line)
        .map_err(|_| ProofError::NotProved)?
        .unwrap_or_else(|| "null".to_string());
    if method == MATH_START_METHOD {
        let goal = request_params_text(line).map_err(|_| ProofError::NotProved)?;
        let verdict =
            run_one_goal(work_dir, image_digest, &goal, input, output).unwrap_or("NOT PROVED");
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
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<&'static str, ProofError> {
    let pins = load_pins(work_dir, image_digest).map_err(|_| ProofError::PinMismatch)?;
    let mut checker = LeanBatchChecker::with_runner(
        work_dir.to_path_buf(),
        pins.clone(),
        pins,
        false,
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
    // Budgets stay TBD until the measurement spike. A TBD budget fails closed.
    let budget = ProofLoopBudget::TBD;
    let _ = ProofLimits::TBD;
    match run_proof_loop(ProofLoopCall {
        goal,
        budget,
        published_or_relied_on: false,
        checker: &mut checker,
        model: &mut model,
        store: &mut store,
        log: &mut log,
        owner: &owner,
    }) {
        Ok((ProofLoopStop::Proved, _)) => Ok("PROVED"),
        Ok(_) => Ok("NOT PROVED"),
        Err(ProofError::Stub) => Ok("NOT PROVED"),
        Err(err) => Err(err),
    }
}

struct HostModel<'a> {
    input: &'a mut dyn BufRead,
    output: &'a mut dyn Write,
    next_id: u64,
}

impl ProofModelPort for HostModel<'_> {
    fn propose(&mut self, goal: &str, prior_errors: &str) -> Result<String, ProofError> {
        let prompt = format!("{goal}\n{prior_errors}");
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let line = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{MATH_MODEL_METHOD}\",\"params\":{}}}\n",
            encode_json_string(&prompt)
        );
        self.output
            .write_all(line.as_bytes())
            .map_err(|_| ProofError::NotProved)?;
        self.output.flush().map_err(|_| ProofError::NotProved)?;
        let mut reply = String::new();
        self.input
            .read_line(&mut reply)
            .map_err(|_| ProofError::NotProved)?;
        response_result_text(&reply).map_err(|_| ProofError::NotProved)
    }
}

struct NeverStop;

impl OwnerStopPort for NeverStop {
    fn owner_stopped(&self) -> bool {
        false
    }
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
    fn math_model_is_not_an_inbound_method() {
        let reply = reply_for(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"math.model\",\"params\":\"goal\"}\n",
        );
        assert!(reply.contains("Method not found"), "{reply}");
    }
}
