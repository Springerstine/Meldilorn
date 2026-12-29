// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Append-only proof log. ADR-0024 requires a SHA-384 hash chain.
//! Each entry holds the content hash and the previous entry hash.
//! Full prompts and answers live in files named by hash.
//! This log does not store hosted keys. Signing stays later and, if added,
//! is hybrid Ed25519 plus ML-DSA-65. The chain hash is SHA-384 only.

use std::path::{Path, PathBuf};

use crate::proof::{proof_hash_hex, ProofError, ProofLogEntry, ProofLogPort, PROOF_HASH};
use crate::proof_fs::{self, PROOF_FILE_MAX};

const HASH_HEX_LEN: usize = 96;
const KIND_MAX: usize = 32;
const CONTENT_MAX: usize = PROOF_FILE_MAX;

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
        proof_fs::ensure_private_dir(&root)?;
        proof_fs::ensure_private_dir(&root.join("content"))?;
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

    /// Write `content` to a file named by its SHA-384 hash. Redact a hosted key and keep going.
    pub fn store_content(&mut self, content: &str) -> Result<String, ProofError> {
        let redacted = redact_hosted_key(content);
        if redacted.len() > CONTENT_MAX {
            return Err(ProofError::NotProved);
        }
        let hash = proof_hash_hex(&redacted);
        let path = self.root.join("content").join(&hash);
        proof_fs::write_new_or_same(&path, redacted.as_bytes())?;
        Ok(hash)
    }

    /// Read a content file named by hash. The bytes must match the name.
    pub fn load_content(&self, hash: &str) -> Result<String, ProofError> {
        require_hash(hash)?;
        let path = self.root.join("content").join(hash);
        let text = proof_fs::read_capped_string(&path, CONTENT_MAX)?;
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
        if !proof_fs::path_present(&path)? {
            return Ok(());
        }
        let text = proof_fs::read_capped_string(&path, PROOF_FILE_MAX)?;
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
        let line = format!(
            "{} {} {}\n",
            entry.content_hash, entry.prev_hash, entry.kind
        );
        proof_fs::append_capped(&self.chain_path(), line.as_bytes(), PROOF_FILE_MAX)?;
        self.head = hash_entry(entry);
        Ok(())
    }

    fn head_hash(&self) -> Result<String, ProofError> {
        Ok(self.head.clone())
    }

    fn store_content(&mut self, content: &str) -> Result<String, ProofError> {
        HashChainProofLog::store_content(self, content)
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

const HOSTED_KEY_NEEDLES: [&str; 16] = [
    "sk-",
    "sk_live",
    "sk_test",
    "api_key",
    "apikey",
    "api-key",
    "hosted_key",
    "-----begin",
    "authorization:",
    "bearer ",
    "password",
    "secret_key",
    "private_key",
    "token=",
    "xoxb-",
    "xoxp-",
];

fn refuse_hosted_key(content: &str) -> Result<(), ProofError> {
    let lower = content.to_ascii_lowercase();
    if HOSTED_KEY_NEEDLES
        .iter()
        .any(|needle| lower.contains(needle))
    {
        Err(ProofError::NotProved)
    } else {
        Ok(())
    }
}

fn redact_hosted_key(content: &str) -> String {
    if refuse_hosted_key(content).is_err() {
        format!("[redacted: possible secret, {} bytes]", content.len())
    } else {
        content.to_string()
    }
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = std::fs::metadata(&root).expect("dir").permissions().mode() & 0o777;
            let file_mode = std::fs::metadata(&named)
                .expect("file")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(dir_mode, 0o700);
            assert_eq!(file_mode, 0o600);
        }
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
        let samples = [
            ("sk-", "sk-hosted-secret", "hosted-secret"),
            (
                "bearer",
                "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig",
                "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig",
            ),
            (
                "pem",
                "-----BEGIN PRIVATE KEY-----\nMIIBsecretbytes\n-----END PRIVATE KEY-----",
                "MIIBsecretbytes",
            ),
            ("token", "token=supersecrettoken", "supersecrettoken"),
            ("xoxb", "xoxb-123-secret", "123-secret"),
        ];
        for (label, content, secret) in samples {
            let hash = log.store_content(content).expect(label);
            let stored = log.load_content(&hash).expect("load");
            assert!(
                stored.starts_with("[redacted: possible secret,"),
                "{stored}"
            );
            assert!(!stored.contains(secret), "{stored}");
            assert_no_secret_on_disk(&root, secret);
            let entry = log.append_content("answer", content).expect("append");
            let again = log.load_content(&entry.content_hash).expect("again");
            assert!(!again.contains(secret), "{again}");
            assert_no_secret_on_disk(&root, secret);
        }
        assert_eq!(
            log.append_content("hosted_key", "prompt"),
            Err(ProofError::NotProved)
        );
        let _ = fs::remove_dir_all(&root);
    }

    fn assert_no_secret_on_disk(root: &Path, secret: &str) {
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).expect("dir") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let bytes = fs::read(&path).expect("read");
                let text = String::from_utf8_lossy(&bytes);
                assert!(
                    !text.contains(secret),
                    "{} still holds secret bytes",
                    path.display()
                );
            }
        }
    }
}
