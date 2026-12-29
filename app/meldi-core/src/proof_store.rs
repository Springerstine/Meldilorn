// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Module-owned proof store. ADR-0024 accepts D2.
//! Attempts live as files in the module work folder, named by goal hash.
//! SQLite waits for the integrator: `meldi-core` has no SQLite crate, and
//! every `Cargo.toml` is held. This store does not open a socket.

use std::path::{Path, PathBuf};

use crate::proof::{proof_hash_hex, CheckResult, ProofError, ProofStorePort, ProofVerdict};
use crate::proof_fs::{self, PROOF_FILE_MAX};

const HASH_HEX_LEN: usize = 96;
const RECORD_MAGIC: &str = "MELDI-PROOF-ATTEMPT 1";
const LEMMA_MAX: usize = 65536;

/// File-backed module store. One folder holds attempts for one work tree.
#[derive(Debug, Clone)]
pub struct ModuleProofStore {
    root: PathBuf,
}

impl ModuleProofStore {
    /// Open or create the store under `root`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ProofError> {
        let root = root.as_ref().to_path_buf();
        proof_fs::ensure_private_dir(&root)?;
        proof_fs::ensure_private_dir(&root.join("attempts"))?;
        proof_fs::ensure_private_dir(&root.join("lemmas"))?;
        Ok(Self { root })
    }

    /// Work folder that holds this store.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Save one lemma text for a goal. The file name is the lemma hash.
    pub fn save_lemma(&mut self, goal_hash: &str, lemma: &str) -> Result<(), ProofError> {
        require_hash(goal_hash)?;
        if lemma.len() > LEMMA_MAX {
            return Err(ProofError::NotProved);
        }
        let lemma_hash = proof_hash_hex(lemma);
        let dir = self.root.join("lemmas").join(goal_hash);
        proof_fs::ensure_private_dir(&dir)?;
        proof_fs::write_new_or_same(&dir.join(&lemma_hash), lemma.as_bytes())
    }

    /// Load lemma texts saved for one goal.
    pub fn load_lemmas(&self, goal_hash: &str) -> Result<Vec<String>, ProofError> {
        require_hash(goal_hash)?;
        let dir = self.root.join("lemmas").join(goal_hash);
        if !proof_fs::path_present(&dir)? {
            return Ok(Vec::new());
        }
        let mut lemmas = Vec::new();
        let entries = std::fs::read_dir(&dir).map_err(|_| ProofError::NotProved)?;
        for entry in entries {
            let entry = entry.map_err(|_| ProofError::NotProved)?;
            let name = entry.file_name();
            let name = name.to_str().ok_or(ProofError::NotProved)?;
            require_hash(name)?;
            let text = proof_fs::read_capped_string(&entry.path(), LEMMA_MAX)?;
            if proof_hash_hex(&text) != name {
                return Err(ProofError::NotProved);
            }
            lemmas.push(text);
        }
        lemmas.sort();
        Ok(lemmas)
    }
}

impl ProofStorePort for ModuleProofStore {
    fn save_attempt(&mut self, goal_hash: &str, record: &CheckResult) -> Result<(), ProofError> {
        require_hash(goal_hash)?;
        if record.goal_hash != goal_hash {
            return Err(ProofError::StatementMismatch);
        }
        require_hash(&record.candidate_hash)?;
        let path = self.root.join("attempts").join(goal_hash);
        proof_fs::append_capped(&path, encode_record(record).as_bytes(), PROOF_FILE_MAX)?;
        Ok(())
    }

    fn load_attempts(&self, goal_hash: &str) -> Result<Vec<CheckResult>, ProofError> {
        require_hash(goal_hash)?;
        let path = self.root.join("attempts").join(goal_hash);
        if !proof_fs::path_present(&path)? {
            return Ok(Vec::new());
        }
        let text = proof_fs::read_capped_string(&path, PROOF_FILE_MAX)?;
        decode_records(&text)
    }
}

fn require_hash(hash: &str) -> Result<(), ProofError> {
    if hash.len() == HASH_HEX_LEN
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        Ok(())
    } else {
        Err(ProofError::NotProved)
    }
}

fn encode_record(record: &CheckResult) -> String {
    let mut out = String::new();
    out.push_str(RECORD_MAGIC);
    out.push('\n');
    push_field(&mut out, "verdict", verdict_name(record.verdict));
    push_field(&mut out, "goal_hash", &record.goal_hash);
    push_field(&mut out, "candidate_hash", &record.candidate_hash);
    push_field(&mut out, "exit_status", &record.exit_status.to_string());
    push_field(
        &mut out,
        "has_sorry",
        if record.has_sorry { "true" } else { "false" },
    );
    push_field(
        &mut out,
        "comparator_paranoid",
        if record.comparator_paranoid {
            "true"
        } else {
            "false"
        },
    );
    push_field(
        &mut out,
        "axiom_report",
        if record.axiom_report { "true" } else { "false" },
    );
    push_field(&mut out, "lean_toolchain", &escape(&record.lean_toolchain));
    push_field(&mut out, "mathlib_commit", &escape(&record.mathlib_commit));
    push_field(&mut out, "image_digest", &escape(&record.image_digest));
    push_field(&mut out, "axioms", &escape(&record.axioms.join("\u{1f}")));
    push_field(&mut out, "messages", &escape(&record.messages));
    out.push_str("END\n");
    out
}

fn push_field(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push('=');
    out.push_str(value);
    out.push('\n');
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{1f}' => out.push_str("\\x1f"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(text: &str) -> Result<String, ProofError> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('x') => {
                let a = chars.next();
                let b = chars.next();
                if a == Some('1') && b == Some('f') {
                    out.push('\u{1f}');
                } else {
                    return Err(ProofError::NotProved);
                }
            }
            _ => return Err(ProofError::NotProved),
        }
    }
    Ok(out)
}

fn verdict_name(verdict: ProofVerdict) -> &'static str {
    match verdict {
        // Option C: a Proved record is stored as NotProved.
        ProofVerdict::Proved | ProofVerdict::NotProved => "NotProved",
        ProofVerdict::Timeout => "Timeout",
        ProofVerdict::Error => "Error",
    }
}

fn parse_verdict(name: &str) -> Result<ProofVerdict, ProofError> {
    match name {
        // Option C: a stored Proved is downgraded. It is not returned.
        "Proved" | "NotProved" => Ok(ProofVerdict::NotProved),
        "Timeout" => Ok(ProofVerdict::Timeout),
        "Error" => Ok(ProofVerdict::Error),
        _ => Err(ProofError::NotProved),
    }
}

fn decode_records(text: &str) -> Result<Vec<CheckResult>, ProofError> {
    let mut records = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }
        if line != RECORD_MAGIC {
            return Err(ProofError::NotProved);
        }
        let mut fields = Vec::new();
        loop {
            let Some(next) = lines.next() else {
                return Err(ProofError::NotProved);
            };
            if next == "END" {
                break;
            }
            fields.push(next);
        }
        records.push(decode_fields(&fields)?);
    }
    Ok(records)
}

fn decode_fields(fields: &[&str]) -> Result<CheckResult, ProofError> {
    let verdict = parse_verdict(field(fields, "verdict")?)?;
    let goal_hash = field(fields, "goal_hash")?.to_string();
    let candidate_hash = field(fields, "candidate_hash")?.to_string();
    require_hash(&goal_hash)?;
    require_hash(&candidate_hash)?;
    let exit_status = field(fields, "exit_status")?
        .parse()
        .map_err(|_| ProofError::NotProved)?;
    let has_sorry = parse_bool(field(fields, "has_sorry")?)?;
    let comparator_paranoid = parse_bool(field(fields, "comparator_paranoid")?)?;
    let axiom_report = match field(fields, "axiom_report") {
        Ok(text) => parse_bool(text)?,
        Err(_) => false,
    };
    let lean_toolchain = unescape(field(fields, "lean_toolchain")?)?;
    let mathlib_commit = unescape(field(fields, "mathlib_commit")?)?;
    let image_digest = unescape(field(fields, "image_digest")?)?;
    let axioms_text = unescape(field(fields, "axioms")?)?;
    let axioms = if axioms_text.is_empty() {
        Vec::new()
    } else {
        axioms_text
            .split('\u{1f}')
            .map(ToString::to_string)
            .collect()
    };
    let messages = unescape(field(fields, "messages")?)?;
    Ok(CheckResult {
        verdict,
        goal_hash,
        candidate_hash,
        exit_status,
        messages,
        axioms,
        has_sorry,
        lean_toolchain,
        mathlib_commit,
        image_digest,
        comparator_paranoid,
        axiom_report,
    })
}

fn field<'a>(fields: &'a [&str], name: &str) -> Result<&'a str, ProofError> {
    let prefix = format!("{name}=");
    fields
        .iter()
        .find_map(|line| line.strip_prefix(&prefix))
        .ok_or(ProofError::NotProved)
}

fn parse_bool(text: &str) -> Result<bool, ProofError> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ProofError::NotProved),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::proof::ProofVerdict;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("meldi-proof-store-{label}-{nanos}"))
    }

    fn sample(goal: &str, verdict: ProofVerdict) -> CheckResult {
        CheckResult {
            verdict,
            goal_hash: proof_hash_hex(goal),
            candidate_hash: proof_hash_hex("candidate"),
            exit_status: 1,
            messages: "line1\nline2".to_string(),
            axioms: vec!["propext".to_string()],
            has_sorry: false,
            lean_toolchain: "leanprover/lean4:pinned".to_string(),
            mathlib_commit: "pinned".to_string(),
            image_digest: "sha256:00".to_string(),
            comparator_paranoid: false,
            axiom_report: false,
        }
    }

    #[test]
    fn store_saves_and_loads_attempts() {
        let root = temp_root("roundtrip");
        let mut store = ModuleProofStore::open(&root).expect("open");
        let record = sample("True", ProofVerdict::NotProved);
        store
            .save_attempt(&record.goal_hash, &record)
            .expect("save");
        let loaded = store.load_attempts(&record.goal_hash).expect("load");
        assert_eq!(loaded, vec![record]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn store_downgrades_a_stored_proved_record() {
        let root = temp_root("proved");
        let mut store = ModuleProofStore::open(&root).expect("open");
        let record = sample("True", ProofVerdict::Proved);
        store
            .save_attempt(&record.goal_hash, &record)
            .expect("save");
        let path = root.join("attempts").join(&record.goal_hash);
        let text = fs::read_to_string(&path).expect("file");
        assert!(!text.contains("verdict=Proved"), "{text}");
        let loaded = store.load_attempts(&record.goal_hash).expect("load");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].verdict, ProofVerdict::NotProved);
        let raw = text.replace("NotProved", "Proved");
        fs::write(&path, raw).expect("rewrite");
        let reloaded = store.load_attempts(&record.goal_hash).expect("reload");
        assert_eq!(reloaded[0].verdict, ProofVerdict::NotProved);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn store_refuses_a_path_hash() {
        let root = temp_root("bad-hash");
        let store = ModuleProofStore::open(&root).expect("open");
        assert_eq!(
            store.load_attempts("../etc/passwd"),
            Err(ProofError::NotProved)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn store_saves_lemmas_by_hash() {
        let root = temp_root("lemma");
        let mut store = ModuleProofStore::open(&root).expect("open");
        let goal_hash = proof_hash_hex("True");
        store.save_lemma(&goal_hash, "lemma True").expect("lemma");
        assert_eq!(
            store.load_lemmas(&goal_hash).expect("load"),
            vec!["lemma True".to_string()]
        );
        let named = root
            .join("lemmas")
            .join(&goal_hash)
            .join(proof_hash_hex("lemma True"));
        assert!(named.is_file());
        let _ = fs::remove_dir_all(&root);
    }
}
