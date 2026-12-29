// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Append-only proof log. ADR-0024 requires a SHA-384 hash chain.
//! Each entry holds the content hash and the previous entry hash.
//! Full prompts and answers live in files named by hash.
//! This log does not store hosted keys. Signing stays later and, if added,
//! is hybrid Ed25519 plus ML-DSA-65. The chain hash is SHA-384 only.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::proof::{proof_hash_hex, ProofError, ProofLogEntry, ProofLogPort, PROOF_HASH};

const HASH_HEX_LEN: usize = 96;
const KIND_MAX: usize = 32;

/// File-backed SHA-384 hash chain.
#[derive(Debug, Clone)]
pub struct HashChainProofLog {
    root: PathBuf,
    head: String,
}

impl HashChainProofLog {
    /// Open or create the log under `root`. A broken chain fails closed.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ProofError> {
        if PROOF_HASH != "SHA-384" {
            return Err(ProofError::NotProved);
        }
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(root.join("content")).map_err(|_| ProofError::NotProved)?;
        let mut log = Self {
            root,
            head: genesis_hash(),
        };
        log.replay()?;
        Ok(log)
    }

    /// Work folder that holds this log.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Hash of the last accepted entry, or the genesis hash.
    pub fn head_hash(&self) -> &str {
        &self.head
    }

    /// SHA-384 of the empty genesis message.
    pub fn genesis_hash() -> String {
        genesis_hash()
    }

    /// Hash of one chain entry. SHA-384 only.
    pub fn entry_hash(entry: &ProofLogEntry) -> String {
        hash_entry(entry)
    }

    /// Write `content` to a file named by its SHA-384 hash. Refuse a hosted key.
    pub fn store_content(&mut self, content: &str) -> Result<String, ProofError> {
        refuse_hosted_key(content)?;
        let hash = proof_hash_hex(content);
        let path = self.root.join("content").join(&hash);
        write_new_or_same(&path, content.as_bytes())?;
        Ok(hash)
    }

    /// Read a content file named by hash. The bytes must match the name.
    pub fn load_content(&self, hash: &str) -> Result<String, ProofError> {
        require_hash(hash)?;
        let path = self.root.join("content").join(hash);
        let mut text = String::new();
        fs::File::open(&path)
            .and_then(|mut file| file.read_to_string(&mut text))
            .map_err(|_| ProofError::NotProved)?;
        if proof_hash_hex(&text) != hash {
            return Err(ProofError::NotProved);
        }
        refuse_hosted_key(&text)?;
        Ok(text)
    }

    /// Store content, then append a chain entry of `kind`.
    pub fn append_content(
        &mut self,
        kind: &str,
        content: &str,
    ) -> Result<ProofLogEntry, ProofError> {
        require_kind(kind)?;
        let content_hash = self.store_content(content)?;
        let entry = ProofLogEntry {
            content_hash,
            prev_hash: self.head.clone(),
            kind: kind.to_string(),
        };
        self.append(&entry)?;
        Ok(entry)
    }

    fn replay(&mut self) -> Result<(), ProofError> {
        let path = self.chain_path();
        if !path.exists() {
            return Ok(());
        }
        let mut text = String::new();
        fs::File::open(&path)
            .and_then(|mut file| file.read_to_string(&mut text))
            .map_err(|_| ProofError::NotProved)?;
        let mut expected_prev = genesis_hash();
        for line in text.lines() {
            if line.is_empty() {
                continue;
            }
            let entry = parse_line(line)?;
            if entry.prev_hash != expected_prev {
                return Err(ProofError::NotProved);
            }
            expected_prev = hash_entry(&entry);
        }
        self.head = expected_prev;
        Ok(())
    }

    fn chain_path(&self) -> PathBuf {
        self.root.join("chain.log")
    }
}

impl ProofLogPort for HashChainProofLog {
    fn append(&mut self, entry: &ProofLogEntry) -> Result<(), ProofError> {
        require_hash(&entry.content_hash)?;
        require_hash(&entry.prev_hash)?;
        require_kind(&entry.kind)?;
        if entry.prev_hash != self.head {
            return Err(ProofError::NotProved);
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.chain_path())
            .map_err(|_| ProofError::NotProved)?;
        let line = format!(
            "{} {} {}\n",
            entry.content_hash, entry.prev_hash, entry.kind
        );
        file.write_all(line.as_bytes())
            .map_err(|_| ProofError::NotProved)?;
        file.flush().map_err(|_| ProofError::NotProved)?;
        self.head = hash_entry(entry);
        Ok(())
    }
}

fn genesis_hash() -> String {
    proof_hash_hex("")
}

fn hash_entry(entry: &ProofLogEntry) -> String {
    proof_hash_hex(&format!(
        "{}\n{}\n{}\n",
        entry.content_hash, entry.prev_hash, entry.kind
    ))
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

fn require_kind(kind: &str) -> Result<(), ProofError> {
    if kind.is_empty() || kind.len() > KIND_MAX {
        return Err(ProofError::NotProved);
    }
    if kind.eq_ignore_ascii_case("key")
        || kind.eq_ignore_ascii_case("secret")
        || kind.to_ascii_lowercase().contains("key")
    {
        return Err(ProofError::NotProved);
    }
    if kind
        .bytes()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_'))
    {
        Ok(())
    } else {
        Err(ProofError::NotProved)
    }
}

fn refuse_hosted_key(content: &str) -> Result<(), ProofError> {
    let lower = content.to_ascii_lowercase();
    if lower.contains("sk-")
        || lower.contains("api_key")
        || lower.contains("apikey")
        || lower.contains("hosted_key")
        || lower.contains("-----begin")
    {
        Err(ProofError::NotProved)
    } else {
        Ok(())
    }
}

fn write_new_or_same(path: &Path, bytes: &[u8]) -> Result<(), ProofError> {
    if path.exists() {
        let existing = fs::read(path).map_err(|_| ProofError::NotProved)?;
        if existing == bytes {
            return Ok(());
        }
        return Err(ProofError::NotProved);
    }
    fs::write(path, bytes).map_err(|_| ProofError::NotProved)
}

fn parse_line(line: &str) -> Result<ProofLogEntry, ProofError> {
    let mut parts = line.splitn(3, ' ');
    let content_hash = parts.next().ok_or(ProofError::NotProved)?.to_string();
    let prev_hash = parts.next().ok_or(ProofError::NotProved)?.to_string();
    let kind = parts.next().ok_or(ProofError::NotProved)?.to_string();
    require_hash(&content_hash)?;
    require_hash(&prev_hash)?;
    require_kind(&kind)?;
    Ok(ProofLogEntry {
        content_hash,
        prev_hash,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("meldi-proof-log-{label}-{nanos}"))
    }

    #[test]
    fn log_appends_a_sha384_chain() {
        let root = temp_root("chain");
        let mut log = HashChainProofLog::open(&root).expect("open");
        assert_eq!(PROOF_HASH, "SHA-384");
        let first = log.append_content("goal", "True").expect("goal");
        assert_eq!(first.prev_hash, genesis_hash());
        assert_eq!(first.content_hash, proof_hash_hex("True"));
        let second = log
            .append_content("answer", "theorem t : True := trivial")
            .expect("answer");
        assert_eq!(second.prev_hash, HashChainProofLog::entry_hash(&first));
        assert_eq!(
            log.load_content(&first.content_hash).expect("content"),
            "True"
        );
        let named = root.join("content").join(&first.content_hash);
        assert!(named.is_file());
        let reopened = HashChainProofLog::open(&root).expect("reopen");
        assert_eq!(reopened.head_hash(), log.head_hash());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn log_refuses_a_broken_prev_hash() {
        let root = temp_root("break");
        let mut log = HashChainProofLog::open(&root).expect("open");
        let entry = ProofLogEntry {
            content_hash: proof_hash_hex("goal"),
            prev_hash: proof_hash_hex("not-genesis"),
            kind: "goal".to_string(),
        };
        assert_eq!(log.append(&entry), Err(ProofError::NotProved));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn log_does_not_store_a_hosted_key() {
        let root = temp_root("key");
        let mut log = HashChainProofLog::open(&root).expect("open");
        assert_eq!(
            log.store_content("sk-hosted-secret"),
            Err(ProofError::NotProved)
        );
        assert_eq!(
            log.append_content("hosted_key", "prompt"),
            Err(ProofError::NotProved)
        );
        let content_dir = root.join("content");
        let count = fs::read_dir(&content_dir).expect("dir").count();
        assert_eq!(count, 0);
        let _ = fs::remove_dir_all(&root);
    }
}
