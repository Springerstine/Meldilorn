// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 module host for modules that are not MCP tools.
//! ADR-0016 picks this protocol. The host treats module output as untrusted data.
//! MCP stays a separate path. This wave does not add `rmcp`.
//! After the core permission check and a successful adapter start, the host
//! attaches to the container stdin and stdout. One JSON-RPC object occupies
//! one line. A missing pipe, a timeout, or a bad frame fails closed.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::contract::PermissionManifest;
use crate::grant::Approval;
use crate::jsonrpc::{
    parse_request, parse_untrusted_output, JsonRpcError, JSONRPC_LINE_MAX, MODULE_TIMEOUT,
};
use crate::module_gate::{
    check_method_permission, start_checked, ModuleGateError, ModuleStartPlan,
};
use crate::port::SandboxPort;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleHostError {
    Gate(ModuleGateError),
    Frame(JsonRpcError),
    Timeout,
    Stub,
    NoStdio,
    Io,
}

/// One stdio pair for a non-MCP module. The host writes one request line
/// and reads one response line.
pub(crate) trait ModuleStdio {
    fn write_request(&mut self, line: &str) -> Result<(), ModuleHostError>;
    fn read_response(&mut self, timeout: Duration) -> Result<String, ModuleHostError>;
}

/// Stdio over a reader and a writer. A read waits up to the timeout.
/// Container adapters hand this type the started module pipes.
pub(crate) struct IoStdio<R, W> {
    reader: Option<BufReader<R>>,
    writer: W,
}

impl<R: Read, W: Write> IoStdio<R, W> {
    pub(crate) fn new(reader: R, writer: W) -> Self {
        Self {
            reader: Some(BufReader::new(reader)),
            writer,
        }
    }
}

impl<R: Read + Send + 'static, W: Write> ModuleStdio for IoStdio<R, W> {
    fn write_request(&mut self, line: &str) -> Result<(), ModuleHostError> {
        self.writer
            .write_all(line.as_bytes())
            .map_err(|_| ModuleHostError::Io)?;
        if !line.ends_with('\n') {
            self.writer
                .write_all(b"\n")
                .map_err(|_| ModuleHostError::Io)?;
        }
        self.writer.flush().map_err(|_| ModuleHostError::Io)
    }

    fn read_response(&mut self, timeout: Duration) -> Result<String, ModuleHostError> {
        let reader = self.reader.take().ok_or(ModuleHostError::Io)?;
        let (reader, result) = read_line_timeout(reader, timeout)?;
        self.reader = Some(reader);
        result
    }
}

/// Check one request frame. A valid request returns Ok.
pub fn check_request_frame(request_line: &str) -> Result<(), ModuleHostError> {
    if MODULE_TIMEOUT.is_zero() {
        return Err(ModuleHostError::Timeout);
    }
    parse_request(request_line)
        .map(|_| ())
        .map_err(ModuleHostError::Frame)
}

/// Host one non-MCP module. The core checks the frame and the permission
/// list, then starts the adapter. After a successful start, the host attaches
/// to the container stdin and stdout and exchanges one NDJSON line.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn call_stdio(
    approval: Approval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &mut dyn SandboxPort,
    request_line: &str,
) -> Result<String, ModuleHostError> {
    let request = parse_request(request_line).map_err(ModuleHostError::Frame)?;
    check_method_permission(manifest, &request.method).map_err(ModuleHostError::Gate)?;
    start_checked(approval, manifest, offline_only, plan, port).map_err(ModuleHostError::Gate)?;
    let (stdout, stdin) = match port.attach_stdio() {
        Ok(pipes) => pipes,
        Err(_) => {
            let _ = port.stop_module();
            return Err(ModuleHostError::NoStdio);
        }
    };
    let mut io = IoStdio::new(stdout, stdin);
    let result = call_with_stdio(approval, manifest, request_line, &mut io, MODULE_TIMEOUT);
    if result.is_err() {
        let _ = port.stop_module();
    }
    result
}

/// Host one request on a caller-supplied reader and writer.
#[allow(dead_code)]
pub(crate) fn call_stdio_pair<R, W>(
    approval: Approval,
    manifest: &PermissionManifest,
    request_line: &str,
    reader: R,
    writer: W,
) -> Result<String, ModuleHostError>
where
    R: Read + Send + 'static,
    W: Write,
{
    let mut io = IoStdio::new(reader, writer);
    call_with_stdio(approval, manifest, request_line, &mut io, MODULE_TIMEOUT)
}

/// Exchange one request on a supplied stdio pair. The start check already ran.
#[cfg_attr(not(feature = "testkit"), allow(dead_code))]
pub(crate) fn call_with_stdio(
    approval: Approval,
    manifest: &PermissionManifest,
    request_line: &str,
    io: &mut dyn ModuleStdio,
    timeout: Duration,
) -> Result<String, ModuleHostError> {
    if timeout.is_zero() {
        return Err(ModuleHostError::Timeout);
    }
    if approval != Approval::Allow {
        return Err(ModuleHostError::Gate(ModuleGateError::OwnerDenied));
    }
    let request = parse_request(request_line).map_err(ModuleHostError::Frame)?;
    check_method_permission(manifest, &request.method).map_err(ModuleHostError::Gate)?;
    io.write_request(request_line)?;
    let started = Instant::now();
    let reply = io.read_response(timeout)?;
    if started.elapsed() > timeout {
        return Err(ModuleHostError::Timeout);
    }
    parse_untrusted_output(&reply).map_err(ModuleHostError::Frame)?;
    Ok(reply)
}

fn read_line_timeout<R: BufRead + Send + 'static>(
    mut reader: R,
    timeout: Duration,
) -> Result<(R, Result<String, ModuleHostError>), ModuleHostError> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let result = read_capped_line(&mut reader, &mut buf);
        let _ = tx.send((reader, result));
    });
    match rx.recv_timeout(timeout) {
        Ok(pair) => Ok(pair),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(ModuleHostError::Timeout),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(ModuleHostError::Io),
    }
}

fn read_capped_line<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
) -> Result<String, ModuleHostError> {
    loop {
        let available = reader.fill_buf().map_err(|_| ModuleHostError::Io)?;
        if available.is_empty() {
            if buf.is_empty() {
                return Err(ModuleHostError::Io);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|byte| *byte == b'\n') {
            if buf.len() + pos > JSONRPC_LINE_MAX {
                return Err(ModuleHostError::Frame(JsonRpcError::TooLong));
            }
            buf.extend_from_slice(&available[..=pos]);
            reader.consume(pos + 1);
            break;
        }
        if buf.len() + available.len() > JSONRPC_LINE_MAX {
            return Err(ModuleHostError::Frame(JsonRpcError::TooLong));
        }
        let take = available.len();
        buf.extend_from_slice(available);
        reader.consume(take);
    }
    String::from_utf8(buf.clone()).map_err(|_| ModuleHostError::Frame(JsonRpcError::BadJson))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonrpc::JsonRpcError;
    use crate::module_gate::{ContainerRuntime, LocalImage, ModuleStartPlan};
    use crate::port::{SandboxPort, SpyPort};
    use std::io::Cursor;

    fn manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            sandbox_backends: vec!["podman".to_string()],
        }
    }

    fn plan() -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "/tmp/scratch").expect("plan")
    }

    struct EchoIo {
        reply: String,
    }

    impl ModuleStdio for EchoIo {
        fn write_request(&mut self, _line: &str) -> Result<(), ModuleHostError> {
            Ok(())
        }

        fn read_response(&mut self, _timeout: Duration) -> Result<String, ModuleHostError> {
            Ok(self.reply.clone())
        }
    }

    struct HangIo;

    impl ModuleStdio for HangIo {
        fn write_request(&mut self, _line: &str) -> Result<(), ModuleHostError> {
            Ok(())
        }

        fn read_response(&mut self, timeout: Duration) -> Result<String, ModuleHostError> {
            thread::sleep(timeout + Duration::from_millis(20));
            Err(ModuleHostError::Timeout)
        }
    }

    #[test]
    fn a_bad_frame_does_not_start_the_adapter() {
        let mut spy = SpyPort::default();
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut spy,
            "not-json",
        )
        .expect_err("frame");
        assert_eq!(err, ModuleHostError::Frame(JsonRpcError::NotObject));
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_good_frame_still_stops_at_the_stub() {
        let mut spy = SpyPort::default();
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut spy,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
        )
        .expect_err("stub");
        assert_eq!(err, ModuleHostError::Gate(ModuleGateError::Adapter));
        assert_eq!(spy.start_calls, 1);
    }

    struct StartedNoPipe {
        start_calls: u32,
        stop_calls: u32,
    }

    impl SandboxPort for StartedNoPipe {
        fn apply_granted_path(&mut self, _plan: &crate::hold::PathHoldPlan) -> Result<(), String> {
            Ok(())
        }

        fn start_module(&mut self, _plan: &ModuleStartPlan) -> Result<(), String> {
            self.start_calls += 1;
            Ok(())
        }

        fn attach_stdio(&mut self) -> Result<crate::port::ModuleStdioPipes, String> {
            Err("no stdio".to_string())
        }

        fn stop_module(&mut self) -> Result<(), String> {
            self.stop_calls += 1;
            Ok(())
        }
    }

    #[test]
    fn a_missing_pipe_fails_closed() {
        let mut port = StartedNoPipe {
            start_calls: 0,
            stop_calls: 0,
        };
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut port,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
        )
        .expect_err("pipe");
        assert_eq!(err, ModuleHostError::NoStdio);
        assert_eq!(port.start_calls, 1);
        assert_eq!(port.stop_calls, 1);
    }

    #[test]
    fn a_valid_request_frame_passes() {
        check_request_frame("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n").expect("frame");
    }

    #[test]
    fn deny_does_not_write_stdio() {
        let mut io = EchoIo {
            reply: "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ping\"}\n".to_string(),
        };
        let err = call_with_stdio(
            Approval::Deny,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}",
            &mut io,
            MODULE_TIMEOUT,
        )
        .expect_err("deny");
        assert_eq!(err, ModuleHostError::Gate(ModuleGateError::OwnerDenied));
    }

    #[test]
    fn echo_stdio_returns_the_untrusted_reply() {
        let mut io = EchoIo {
            reply: "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ping\"}\n".to_string(),
        };
        let reply = call_with_stdio(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}",
            &mut io,
            MODULE_TIMEOUT,
        )
        .expect("reply");
        assert!(reply.contains("ping"));
    }

    #[test]
    fn a_hung_module_times_out() {
        let mut io = HangIo;
        let err = call_with_stdio(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}",
            &mut io,
            Duration::from_millis(30),
        )
        .expect_err("timeout");
        assert_eq!(err, ModuleHostError::Timeout);
    }

    #[test]
    fn io_stdio_reads_one_capped_line() {
        let input = Cursor::new(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\"}\n".to_vec());
        let reply = call_stdio_pair(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}",
            input,
            Vec::new(),
        )
        .expect("reply");
        parse_untrusted_output(&reply).expect("output");
    }

    #[test]
    fn a_shell_method_does_not_start_the_adapter() {
        let mut spy = SpyPort::default();
        let err = call_stdio(
            Approval::Allow,
            &manifest(),
            false,
            &plan(),
            &mut spy,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"shell.run\"}",
        )
        .expect_err("shell");
        assert_eq!(err, ModuleHostError::Gate(ModuleGateError::NotInManifest));
        assert_eq!(spy.start_calls, 0);
    }
}
