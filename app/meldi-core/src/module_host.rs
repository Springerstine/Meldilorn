// SPDX-License-Identifier: Apache-2.0 OR MIT

//! JSON-RPC 2.0 module host for modules that are not MCP tools.
//! ADR-0016 picks this protocol. The host treats module output as untrusted data.
//! MCP stays a separate path. This wave does not add `rmcp`.
//! After the core permission check and a successful adapter start, the host
//! attaches to the container stdin and stdout. One JSON-RPC object occupies
//! one line. A missing pipe, a timeout, or a bad frame fails closed.
//!
//! A session starts one module and can run more than one call.
//! Drop or `close` stops the module. Module-to-host request routing is the
//! math-module wave's next seam. This wave does not add that routing.
//! The session keeps stdin and stdout so a later wave can add routing.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::contract::PermissionManifest;
use crate::grant::Approval;
use crate::jsonrpc::{
    parse_request, parse_response, parse_untrusted_output, JsonRpcError, JsonValue,
    JSONRPC_LINE_MAX, MODULE_TIMEOUT,
};
use crate::module_gate::{
    check_method_permission, start_checked, stop_checked, ModuleApproval, ModuleGateError,
    ModuleStartPlan,
};
use crate::port::SandboxPort;
use crate::safety::AuditPort;
use crate::safety::Outcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleHostError {
    Gate(ModuleGateError),
    Frame(JsonRpcError),
    Timeout,
    NoStdio,
    Io,
    IdMismatch,
    Closed,
}

/// One stdio pair for a non-MCP module. The host writes one request line
/// and reads one response line.
pub trait ModuleStdio {
    fn write_request(&mut self, line: &str) -> Result<(), ModuleHostError>;
    fn read_response(&mut self, timeout: Duration) -> Result<String, ModuleHostError>;
}

/// Stdio over a reader and a writer. A read waits up to the timeout.
/// Container adapters hand this type the started module pipes.
pub struct IoStdio<R, W> {
    reader: Option<BufReader<R>>,
    writer: Option<W>,
}

impl<R: Read, W: Write> IoStdio<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader: Some(BufReader::new(reader)),
            writer: Some(writer),
        }
    }
}

impl<R: Read + Send + 'static, W: Write + Send + 'static> ModuleStdio for IoStdio<R, W> {
    fn write_request(&mut self, line: &str) -> Result<(), ModuleHostError> {
        let writer = self.writer.take().ok_or(ModuleHostError::Io)?;
        let mut payload = line.as_bytes().to_vec();
        if !line.ends_with('\n') {
            payload.push(b'\n');
        }
        let (writer, result) = write_all_timeout(writer, payload, MODULE_TIMEOUT)?;
        self.writer = Some(writer);
        result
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

/// One started module. More than one call can run. Drop stops the module.
/// A later wave can add module-to-host routing on this handle.
pub struct ModuleSession<'a> {
    port: &'a mut dyn SandboxPort,
    io: Box<dyn ModuleStdio>,
    manifest: PermissionManifest,
    audit: &'a mut dyn AuditPort,
    owner_id: String,
    generation: u64,
    closed: bool,
}

impl ModuleSession<'_> {
    /// Exchange one request. The start check already ran.
    /// Any error closes the session.
    pub fn call(&mut self, request_line: &str) -> Result<String, ModuleHostError> {
        if self.closed {
            return Err(ModuleHostError::Closed);
        }
        let result = call_with_stdio(
            Approval::Allow,
            &self.manifest,
            request_line,
            self.io.as_mut(),
            MODULE_TIMEOUT,
        );
        if result.is_err() {
            let _ = self.close();
        }
        result
    }

    /// Stop the module. A second close is a no-op.
    pub fn close(&mut self) -> Result<(), ModuleHostError> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        stop_checked(self.port, self.generation, self.audit, &self.owner_id)
            .map_err(ModuleHostError::Gate)
    }
}

impl Drop for ModuleSession<'_> {
    fn drop(&mut self) {
        if self.closed {
            return;
        }
        if self.close().is_err() {
            let _ = self.audit.append(crate::safety::AuditRow::module_event(
                &self.owner_id,
                Outcome::Deny,
                "module-stop",
            ));
        }
    }
}

/// Check the permission list and the owner approval, then start and attach.
/// The returned session stops the module on drop or on `close`.
pub fn start_session<'a>(
    approval: &ModuleApproval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &'a mut dyn SandboxPort,
    audit: &'a mut dyn AuditPort,
    owner_id: &str,
) -> Result<ModuleSession<'a>, ModuleHostError> {
    let generation = start_checked(
        approval,
        manifest,
        offline_only,
        plan,
        port,
        audit,
        owner_id,
    )
    .map_err(ModuleHostError::Gate)?;
    let (stdout, stdin) = match port.attach_stdio() {
        Ok(pipes) => pipes,
        Err(_) => {
            let _ = stop_checked(port, generation, audit, owner_id);
            return Err(ModuleHostError::NoStdio);
        }
    };
    Ok(ModuleSession {
        port,
        io: Box::new(IoStdio::new(stdout, stdin)),
        manifest: manifest.clone(),
        audit,
        owner_id: owner_id.to_string(),
        generation,
        closed: false,
    })
}

/// Host one non-MCP module call. The session stops the module when this returns.
pub fn call_stdio(
    approval: &ModuleApproval,
    manifest: &PermissionManifest,
    offline_only: bool,
    plan: &ModuleStartPlan,
    port: &mut dyn SandboxPort,
    request_line: &str,
    audit: (&mut dyn AuditPort, &str),
) -> Result<String, ModuleHostError> {
    let request = parse_request(request_line).map_err(ModuleHostError::Frame)?;
    if request.id.is_none() {
        return Err(ModuleHostError::Frame(JsonRpcError::NotRequest));
    }
    check_method_permission(manifest, &request.method).map_err(ModuleHostError::Gate)?;
    let mut session = start_session(
        approval,
        manifest,
        offline_only,
        plan,
        port,
        audit.0,
        audit.1,
    )?;
    session.call(request_line)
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
    W: Write + Send + 'static,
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
    let Some(request_id) = request.id.clone() else {
        return Err(ModuleHostError::Frame(JsonRpcError::NotRequest));
    };
    check_method_permission(manifest, &request.method).map_err(ModuleHostError::Gate)?;
    io.write_request(request_line)?;
    let started = Instant::now();
    let reply = io.read_response(timeout)?;
    if started.elapsed() > timeout {
        return Err(ModuleHostError::Timeout);
    }
    parse_untrusted_output(&reply).map_err(ModuleHostError::Frame)?;
    let response = parse_response(&reply).map_err(ModuleHostError::Frame)?;
    if !ids_match(&request_id, &response.id) {
        return Err(ModuleHostError::IdMismatch);
    }
    Ok(reply)
}

fn ids_match(request_id: &JsonValue, response_id: &JsonValue) -> bool {
    request_id == response_id
}

fn write_all_timeout<W: Write + Send + 'static>(
    mut writer: W,
    payload: Vec<u8>,
    timeout: Duration,
) -> Result<(W, Result<(), ModuleHostError>), ModuleHostError> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = writer
            .write_all(&payload)
            .and_then(|_| writer.flush())
            .map_err(|_| ModuleHostError::Io);
        let _ = tx.send((writer, result));
    });
    match rx.recv_timeout(timeout) {
        Ok(pair) => Ok(pair),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(ModuleHostError::Timeout),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(ModuleHostError::Io),
    }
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
            return Err(ModuleHostError::Frame(JsonRpcError::NotObject));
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
    use crate::module_gate::{
        ContainerRuntime, LocalImage, MemoryAudit, ModuleApproval, ModuleStartPlan,
    };
    use crate::port::{SandboxPort, SpyPort};
    use std::io::Cursor;

    fn manifest() -> PermissionManifest {
        PermissionManifest {
            files: Vec::new(),
            network: false,
            shell: false,
            secrets: Vec::new(),
            methods: vec!["echo".to_string()],
            sandbox_backends: vec!["podman".to_string()],
        }
    }

    fn plan() -> ModuleStartPlan {
        let image = LocalImage::parse(
            "meldi-echo",
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("image");
        ModuleStartPlan::new(ContainerRuntime::Podman, image, false, "host", "echo").expect("plan")
    }

    fn allow(plan: &ModuleStartPlan, manifest: &PermissionManifest) -> ModuleApproval {
        ModuleApproval::bind(Approval::Allow, manifest, plan)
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
        let mut audit = MemoryAudit::new();
        let held = manifest();
        let start = plan();
        let err = call_stdio(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            "not-json",
            (&mut audit, "owner"),
        )
        .expect_err("frame");
        assert_eq!(err, ModuleHostError::Frame(JsonRpcError::NotObject));
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_good_frame_still_stops_at_the_stub() {
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let held = manifest();
        let start = plan();
        let err = call_stdio(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
            (&mut audit, "owner"),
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

        fn start_module(&mut self, _start: &crate::port::CheckedStart) -> Result<u64, String> {
            self.start_calls += 1;
            Ok(1)
        }

        fn attach_stdio(&mut self) -> Result<crate::port::ModuleStdioPipes, String> {
            Err("no stdio".to_string())
        }

        fn stop_module(&mut self, _generation: u64) -> Result<(), String> {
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
        let mut audit = MemoryAudit::new();
        let held = manifest();
        let start = plan();
        let err = call_stdio(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut port,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
            (&mut audit, "owner"),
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
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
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
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"ping\"}\n",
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
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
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
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
            input,
            Vec::new(),
        )
        .expect("reply");
        parse_untrusted_output(&reply).expect("output");
    }

    #[test]
    fn a_shell_method_does_not_start_the_adapter() {
        let mut spy = SpyPort::default();
        let mut audit = MemoryAudit::new();
        let held = manifest();
        let start = plan();
        let err = call_stdio(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut spy,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"shell.run\"}\n",
            (&mut audit, "owner"),
        )
        .expect_err("shell");
        assert_eq!(err, ModuleHostError::Gate(ModuleGateError::NotInManifest));
        assert_eq!(spy.start_calls, 0);
    }

    #[test]
    fn a_mismatched_response_id_fails_closed() {
        let mut io = EchoIo {
            reply: "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":\"ping\"}\n".to_string(),
        };
        let err = call_with_stdio(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
            &mut io,
            MODULE_TIMEOUT,
        )
        .expect_err("id");
        assert_eq!(err, ModuleHostError::IdMismatch);
    }

    #[test]
    fn a_notification_is_not_a_call() {
        let mut io = EchoIo {
            reply: "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ping\"}\n".to_string(),
        };
        let err = call_with_stdio(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"method\":\"echo\"}\n",
            &mut io,
            MODULE_TIMEOUT,
        )
        .expect_err("notify");
        assert_eq!(err, ModuleHostError::Frame(JsonRpcError::NotRequest));
    }

    #[test]
    fn eof_without_newline_fails_closed() {
        let input = Cursor::new(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"ok\"}".to_vec());
        let err = call_stdio_pair(
            Approval::Allow,
            &manifest(),
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n",
            input,
            Vec::new(),
        )
        .expect_err("eof");
        assert_eq!(err, ModuleHostError::Frame(JsonRpcError::NotObject));
    }

    struct PipePort {
        stop_calls: u32,
        reply: Vec<u8>,
    }

    impl SandboxPort for PipePort {
        fn apply_granted_path(&mut self, _plan: &crate::hold::PathHoldPlan) -> Result<(), String> {
            Ok(())
        }

        fn start_module(&mut self, _start: &crate::port::CheckedStart) -> Result<u64, String> {
            Ok(4)
        }

        fn attach_stdio(&mut self) -> Result<crate::port::ModuleStdioPipes, String> {
            Ok((
                Box::new(Cursor::new(self.reply.clone())),
                Box::new(Vec::<u8>::new()),
            ))
        }

        fn stop_module(&mut self, generation: u64) -> Result<(), String> {
            assert_eq!(generation, 4);
            self.stop_calls += 1;
            Ok(())
        }
    }

    #[test]
    fn a_call_error_closes_the_session() {
        let mut port = PipePort {
            stop_calls: 0,
            reply: b"{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":\"ping\"}\n".to_vec(),
        };
        let mut audit = MemoryAudit::new();
        let held = manifest();
        let start = plan();
        let mut session = start_session(
            &allow(&start, &held),
            &held,
            false,
            &start,
            &mut port,
            &mut audit,
            "owner",
        )
        .expect("session");
        let err = session
            .call("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n")
            .expect_err("id");
        assert_eq!(err, ModuleHostError::IdMismatch);
        let err = session
            .call("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}\n")
            .expect_err("closed");
        assert_eq!(err, ModuleHostError::Closed);
        drop(session);
        assert_eq!(port.stop_calls, 1);
    }
}
