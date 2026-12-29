// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Durable audit log. One JSONL line per row. The line holds no prompt and no answer.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use meldi_core::{AuditError, AuditPort, AuditRow, Outcome};

use crate::private_file;

/// One owner-only audit file.
pub struct FileAudit {
    file: File,
}

impl FileAudit {
    pub fn open(path: &Path) -> Result<Self, AuditError> {
        let parent = path.parent().ok_or(AuditError)?;
        private_file::ensure_private_dir(parent).map_err(|_| AuditError)?;
        if !path.exists() {
            private_file::write_new_private(path, b"").map_err(|_| AuditError)?;
        }
        let file = private_file::open_private_append(path).map_err(|_| AuditError)?;
        Ok(Self { file })
    }
}

impl AuditPort for FileAudit {
    fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| AuditError)?
            .as_secs();
        let line = encode_line(&row, timestamp)?;
        self.file
            .write_all(line.as_bytes())
            .map_err(|_| AuditError)?;
        self.file.write_all(b"\n").map_err(|_| AuditError)?;
        self.file.flush().map_err(|_| AuditError)?;
        self.file.sync_all().map_err(|_| AuditError)?;
        Ok(())
    }
}

fn encode_line(row: &AuditRow, timestamp: u64) -> Result<String, AuditError> {
    let mut line = String::new();
    line.push('{');
    push_field(&mut line, "timestamp", &timestamp.to_string(), true);
    push_string(&mut line, "owner_id", row.owner_id());
    push_string(&mut line, "outcome", outcome_name(row.outcome()));
    push_string(&mut line, "action", row.action());
    if let Some(profile_id) = row.profile_id() {
        push_string(&mut line, "profile_id", profile_id);
    }
    if let Some(kind) = row.model_kind() {
        push_string(&mut line, "model_kind", kind);
    }
    if let Some(name) = row.model_name() {
        push_string(&mut line, "model_name", name);
    }
    if let Some(bytes) = row.prompt_bytes() {
        push_field(&mut line, "prompt_bytes", &bytes.to_string(), false);
    }
    if let Some(bytes) = row.answer_bytes() {
        push_field(&mut line, "answer_bytes", &bytes.to_string(), false);
    }
    if let Some(depth) = row.requested_loop_depth() {
        match depth {
            Some(value) => push_field(&mut line, "loop_depth", &value.to_string(), false),
            None => push_field(&mut line, "loop_depth", "null", false),
        }
    }
    if let Some(status) = row.loop_depth_status() {
        push_string(&mut line, "loop_depth_status", status.as_str());
    }
    line.push('}');
    Ok(line)
}

fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Allow => "allow",
        Outcome::Ask => "ask",
        Outcome::Deny => "deny",
        Outcome::Error => "error",
    }
}

fn push_string(line: &mut String, key: &str, value: &str) {
    line.push(',');
    push_key(line, key);
    line.push('"');
    for ch in value.chars() {
        match ch {
            '"' => line.push_str("\\\""),
            '\\' => line.push_str("\\\\"),
            control if control.is_control() => {}
            other => line.push(other),
        }
    }
    line.push('"');
}

fn push_field(line: &mut String, key: &str, value: &str, first: bool) {
    if !first {
        line.push(',');
    }
    push_key(line, key);
    line.push_str(value);
}

fn push_key(line: &mut String, key: &str) {
    line.push('"');
    line.push_str(key);
    line.push('"');
    line.push(':');
}

#[cfg(test)]
mod tests {
    use super::FileAudit;
    use meldi_core::{AuditPort, AuditRow, Outcome};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch() -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-audit-{nanos}-{n}"));
        std::fs::create_dir_all(&root).expect("dir");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");
        root
    }

    #[test]
    fn a_model_run_line_has_counts_and_a_timestamp() {
        let root = scratch();
        let path = root.join("audit.jsonl");
        let mut audit = FileAudit::open(&path).expect("open");
        let row = AuditRow::model_run(
            "owner",
            "home",
            meldi_core::LocalKind::Ollama,
            "llama3",
            Outcome::Allow,
            meldi_core::ModelRunNote {
                prompt_bytes: 4,
                answer_bytes: 8,
                loop_depth: None,
                loop_status: meldi_core::LoopDepthAudit::RuntimeDefault,
            },
        );
        audit.append(row).expect("append");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("\"action\":\"model-run\""));
        assert!(text.contains("\"prompt_bytes\":4"));
        assert!(text.contains("\"answer_bytes\":8"));
        assert!(text.contains("\"loop_depth\":null"));
        assert!(text.contains("\"loop_depth_status\":\"runtime-default\""));
        assert!(text.contains("\"timestamp\":"));
        assert!(!text.contains("prompt-secret"));
        assert!(!text.contains("answer-secret"));
        let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_symlink_and_a_wide_mode_are_rejected() {
        let root = scratch();
        let path = root.join("audit.jsonl");
        FileAudit::open(&path).expect("create");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o644);
        std::fs::set_permissions(&path, perms).expect("chmod");
        assert!(FileAudit::open(&path).is_err());
        std::fs::remove_file(&path).expect("remove");
        std::os::unix::fs::symlink("elsewhere", &path).expect("link");
        assert!(FileAudit::open(&path).is_err());
        assert!(!root.join("elsewhere").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_closed_pipe_fails_the_append() {
        use std::os::fd::OwnedFd;
        let (read, write) = std::io::pipe().expect("pipe");
        drop(read);
        let file = std::fs::File::from(OwnedFd::from(write));
        let mut audit = FileAudit { file };
        let row = AuditRow::profile_import("owner", Outcome::Allow);
        assert!(audit.append(row).is_err());
    }
}
