// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Profile commands and the loopback listener.
//! The bearer token and the cert pin stay in this process.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use meldi_core::{
    AuditPort, AuditRow, LocalKind, LocalTarget, ModelRef, Outcome, Profile, ProfileStore,
};
#[cfg(test)]
use meldi_local::health_is_pq;
use meldi_local::{read_answer_text, ListenError, LocalClient, LoopbackListener};
use meldi_store::{FileAudit, LocalEndpointConfig, DEFAULT_PORTS};

const OWNER_ID: &str = "local-owner";

/// The running listener and the owner directory.
pub struct Demo {
    owner_dir: PathBuf,
    listener: LoopbackListener,
    server: std::sync::Mutex<Option<JoinHandle<()>>>,
}

impl Demo {
    pub fn owner_dir(&self) -> &Path {
        &self.owner_dir
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.listener.port()
    }

    #[cfg(test)]
    pub fn bearer_hex(&self) -> String {
        self.listener.bearer_hex()
    }

    #[cfg(test)]
    pub fn pin_hex(&self) -> &str {
        self.listener.pin_hex()
    }

    pub fn start_at(owner_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(owner_dir).map_err(|_| "the owner directory was not created")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(owner_dir)
                .map_err(|_| "the owner directory was not read")?
                .permissions();
            perms.set_mode(0o700);
            std::fs::set_permissions(owner_dir, perms)
                .map_err(|_| "the owner directory mode was not set")?;
        }
        let port = free_port()?;
        let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl")).map_err(|_| "audit")?;
        let listener =
            LoopbackListener::start(owner_dir, port, OWNER_ID, &mut audit).map_err(listen_text)?;
        let background = listener.clone();
        let audit_path = owner_dir.join("audit.jsonl");
        let server = std::thread::spawn(move || serve_loop(background, audit_path));
        Ok(Self {
            owner_dir: owner_dir.to_path_buf(),
            listener,
            server: std::sync::Mutex::new(Some(server)),
        })
    }

    pub fn shutdown(&self) {
        self.listener.stop();
        if let Ok(mut slot) = self.server.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }

    #[cfg(test)]
    pub fn health_ok(&self) -> bool {
        health_is_pq(self.listener.port(), &self.bearer_hex(), self.pin_hex()).unwrap_or(false)
    }
}

fn serve_loop(listener: LoopbackListener, audit_path: PathBuf) {
    loop {
        let mut audit = match FileAudit::open(&audit_path) {
            Ok(audit) => audit,
            Err(_) => break,
        };
        if let Err(ListenError::Stopped) = listener.serve_one(OWNER_ID, &mut audit) {
            break;
        }
    }
}

pub fn list_profiles(owner_dir: &Path) -> Result<String, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let rows = store.list().map_err(|_| "the profile list failed")?;
    let mut out = String::from("[");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let (kind, model) = match &row.model {
            Some(model) => (model.kind.as_str(), model.name.as_str()),
            None => ("", ""),
        };
        out.push_str("{\"id\":");
        push_json(&mut out, &row.id);
        out.push_str(",\"name\":");
        push_json(&mut out, &row.name);
        out.push_str(",\"kind\":");
        push_json(&mut out, kind);
        out.push_str(",\"model\":");
        push_json(&mut out, model);
        out.push_str(",\"version\":");
        out.push_str(&row.version.to_string());
        out.push('}');
    }
    out.push(']');
    Ok(out)
}

pub fn save_profile(
    owner_dir: &Path,
    id: &str,
    name: &str,
    kind: &str,
    model_name: &str,
) -> Result<(), String> {
    let kind = LocalKind::parse(kind).ok_or("the model kind is not known")?;
    let model = ModelRef::new(kind, model_name).ok_or("the model name is not allowed")?;
    let profile = Profile::new_with_model(id, OWNER_ID, name, Vec::new(), Some(model))
        .map_err(|_| "the profile was not accepted")?;
    let mut store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    store
        .save(&profile, None, None)
        .map_err(|_| "the profile was not saved")?;
    Ok(())
}

pub fn run_profile(owner_dir: &Path, id: &str, prompt: &str) -> Result<String, String> {
    run_profile_allowing(owner_dir, id, prompt, &DEFAULT_PORTS)
}

/// Product `run_profile` uses ports 11434 and 8080.
/// A test may pass one ephemeral port here.
pub fn run_profile_allowing(
    owner_dir: &Path,
    id: &str,
    prompt: &str,
    ports: &[u16],
) -> Result<String, String> {
    let store = ProfileStore::open(&owner_dir.join("profiles"))
        .map_err(|_| "the profile store did not open")?;
    let latest = store.latest(id).map_err(|_| "the profile was not found")?;
    let profile = store
        .profile_at(id, latest.id())
        .map_err(|_| "the profile was not read")?;
    let model = profile.model().ok_or("the profile has no model")?;
    let endpoint = LocalEndpointConfig::open_with_ports(owner_dir, ports)
        .map_err(|_| "the local model endpoint was not read")?;
    let client = LocalClient::with_timeout(Duration::from_secs(5))
        .map_err(|_| "the client was not built")?;
    let target = LocalTarget {
        base: endpoint.url(),
        kind: model.kind,
        model: &model.name,
        fallback_model: None,
        loop_depth: model.loop_depth,
        prompt,
    };
    let raw = client
        .complete(&target)
        .map_err(|_| "the model did not answer")?;
    let text =
        read_answer_text(model.kind, &raw.text).map_err(|_| "the model answer was not read")?;
    let row = AuditRow::model_run(
        profile.owner_id(),
        profile.id(),
        model.kind,
        &model.name,
        prompt.len() as u64,
        text.len() as u64,
        Outcome::Allow,
    );
    let mut audit = FileAudit::open(&owner_dir.join("audit.jsonl"))
        .map_err(|_| "the audit file was not opened")?;
    audit
        .append(row)
        .map_err(|_| "the audit row was not written")?;
    Ok(text)
}

fn push_json(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            control if control.is_control() => {}
            other => out.push(other),
        }
    }
    out.push('"');
}

fn free_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| "no free port".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "no free port".to_string())?
        .port();
    if !(1024..=65535).contains(&port) {
        return Err("no free port".to_string());
    }
    Ok(port)
}

fn listen_text(err: ListenError) -> String {
    err.to_string()
}

#[cfg(test)]
mod tests {
    use super::{list_profiles, run_profile, run_profile_allowing, save_profile, Demo};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn the_shell_saves_lists_and_runs_one_local_model() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("meldi-e2e-{nanos}"));
        std::fs::create_dir_all(&root).expect("root");
        let mut perms = std::fs::metadata(&root).expect("meta").permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&root, perms).expect("mode");

        let model = TcpListener::bind("127.0.0.1:0").expect("model");
        let model_port = model.local_addr().expect("addr").port();
        thread::spawn(move || {
            let Ok((mut sock, _)) = model.accept() else {
                return;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if let Some(end) = buf.windows(4).position(|mark| mark == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&buf[..end]);
                    let need = headers.lines().find_map(|line| {
                        let rest = line
                            .strip_prefix("Content-Length:")
                            .or_else(|| line.strip_prefix("content-length:"))?;
                        rest.trim().parse::<usize>().ok()
                    });
                    if buf.len() >= end + 4 + need.unwrap_or(0) {
                        break;
                    }
                }
                if buf.len() > 8192 {
                    break;
                }
            }
            let body = r#"{"response":"answer-secret-xyz","eval_count":1.5e1}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes());
        });

        let url = format!("http://127.0.0.1:{model_port}/");
        meldi_store::LocalEndpointConfig::write_with_ports(&root, &url, &[model_port])
            .expect("endpoint");

        let demo = Demo::start_at(&root).expect("listener");
        assert_eq!(demo.owner_dir(), root.as_path());
        assert!((1024..=65535).contains(&demo.port()));
        save_profile(&root, "home", "Home", "ollama", "llama3").expect("save");
        let listed = list_profiles(&root).expect("list");
        assert!(listed.contains("\"id\":\"home\""));
        assert!(listed.contains("\"name\":\"Home\""));
        assert!(listed.contains("\"kind\":\"ollama\""));
        assert!(listed.contains("\"model\":\"llama3\""));
        let answer =
            run_profile_allowing(&root, "home", "prompt-secret-xyz", &[model_port]).expect("run");
        assert_eq!(answer, "answer-secret-xyz");
        assert!(run_profile(&root, "home", "prompt-secret-xyz").is_err());

        let audit = std::fs::read_to_string(root.join("audit.jsonl")).expect("audit");
        let runs = audit.matches("\"action\":\"model-run\"").count();
        assert_eq!(runs, 1);
        assert!(audit.contains("\"prompt_bytes\":"));
        assert!(audit.contains("\"answer_bytes\":"));
        assert!(audit.contains("\"timestamp\":"));
        assert!(!audit.contains("prompt-secret-xyz"));
        assert!(!audit.contains("answer-secret-xyz"));
        let mode = std::fs::metadata(root.join("audit.jsonl"))
            .expect("audit meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        assert!(demo.health_ok());
        let token = root.join("listen-token");
        let pin = root.join("listen-cert.sha384");
        assert!(token.is_file());
        assert!(pin.is_file());
        demo.shutdown();
        assert!(!token.exists());
        assert!(!pin.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
