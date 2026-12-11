// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Built-in trust verifier. It uses aws-lc-rs 1.19.0.
//! Hashes are SHA-384 only. This module does not listen.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{digest, SHA384};
use aws_lc_rs::signature::{
    Ed25519KeyPair, KeyPair, PqdsaKeyPair, UnparsedPublicKey, ED25519, ML_DSA_65,
};
use meldi_core::{
    encode_envelope, parse_envelope, parse_keyset, parse_revocation_ids, signed_message, AuditPort,
    AuditRow, ParsedEnvelope, TrustDeny, TrustKey, TrustKind, TrustVerifier, DIGEST_LEN,
    ENVELOPE_LEN, KEY_ID_LEN,
};

const ED_PUB: usize = 32;
const MLDSA_PUB: usize = 1952;
const ED_SIG: usize = 64;
const MLDSA_SIG: usize = 3309;

/// Inputs for one verifier. The core stays free of crypto crates.
pub struct TrustParts<A> {
    pub root_ed: [u8; ED_PUB],
    pub root_mldsa: [u8; MLDSA_PUB],
    pub keyset_artifact: Vec<u8>,
    pub keyset_envelope: Vec<u8>,
    pub revocation_path: PathBuf,
    pub generation_path: PathBuf,
    pub owner_ed: Ed25519KeyPair,
    pub owner_mldsa: PqdsaKeyPair,
    pub owner_id: String,
    pub audit: A,
}

/// Host verifier. The core stays free of crypto crates.
pub struct AwsLcVerifier<A> {
    root_ed: [u8; ED_PUB],
    root_mldsa: [u8; MLDSA_PUB],
    keyset_artifact: Vec<u8>,
    keyset_envelope: Vec<u8>,
    revocation_path: PathBuf,
    generation_path: PathBuf,
    owner_ed: Ed25519KeyPair,
    owner_mldsa: PqdsaKeyPair,
    owner_id: String,
    audit: A,
}

impl<A: AuditPort> AwsLcVerifier<A> {
    /// `owner_ed` and `owner_mldsa` sign a revocation. Their public keys sit in the keyset.
    pub fn new(parts: TrustParts<A>) -> Self {
        Self {
            root_ed: parts.root_ed,
            root_mldsa: parts.root_mldsa,
            keyset_artifact: parts.keyset_artifact,
            keyset_envelope: parts.keyset_envelope,
            revocation_path: parts.revocation_path,
            generation_path: parts.generation_path,
            owner_ed: parts.owner_ed,
            owner_mldsa: parts.owner_mldsa,
            owner_id: parts.owner_id,
            audit: parts.audit,
        }
    }

    fn deny(&mut self, reason: TrustDeny) -> Result<(), TrustDeny> {
        self.audit
            .append(AuditRow::trust_deny(&self.owner_id))
            .map_err(|_| TrustDeny::AuditFailed)?;
        Err(reason)
    }

    fn trusted_keys(&self) -> Result<Vec<TrustKey>, TrustDeny> {
        let parsed = parse_envelope(&self.keyset_envelope)?;
        if parsed.kind != TrustKind::Keyset {
            return Err(TrustDeny::BadKind);
        }
        if !same(&parsed.key_id, &key_id(&self.root_ed, &self.root_mldsa)) {
            return Err(TrustDeny::UnknownKey);
        }
        if !same(&parsed.digest, &sha384(&self.keyset_artifact)) {
            return Err(TrustDeny::DigestMismatch);
        }
        let message = signed_message(&parsed);
        verify_both(
            &self.root_ed,
            &self.root_mldsa,
            &message,
            &parsed.ed25519_sig,
            &parsed.mldsa_sig,
        )?;
        parse_keyset(&self.keyset_artifact)
    }

    fn read_generation(&self) -> Result<u64, TrustDeny> {
        match fs::read(&self.generation_path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(_) => Err(TrustDeny::LowGeneration),
            Ok(bytes) if bytes.len() == 8 => {
                let mut wide = [0u8; 8];
                wide.copy_from_slice(&bytes);
                Ok(u64::from_be_bytes(wide))
            }
            Ok(_) => Err(TrustDeny::LowGeneration),
        }
    }

    fn write_generation(&self, generation: u64) -> Result<(), TrustDeny> {
        write_private(&self.generation_path, &generation.to_be_bytes())
    }

    fn read_revoked(&self, keys: &[TrustKey]) -> Result<Vec<[u8; KEY_ID_LEN]>, TrustDeny> {
        match fs::symlink_metadata(&self.revocation_path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(TrustDeny::RevocationUnreadable),
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
                return Err(TrustDeny::RevocationUnreadable);
            }
            Ok(_) => {}
        }
        let bytes = fs::read(&self.revocation_path).map_err(|_| TrustDeny::RevocationUnreadable)?;
        if bytes.len() < ENVELOPE_LEN {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let parsed =
            parse_envelope(&bytes[..ENVELOPE_LEN]).map_err(|_| TrustDeny::RevocationUnreadable)?;
        if parsed.kind != TrustKind::Revocation {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let artifact = &bytes[ENVELOPE_LEN..];
        if !same(&parsed.digest, &sha384(artifact)) {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let Some(key) = keys
            .iter()
            .find(|key| same(&key_id(&key.ed25519, &key.mldsa65), &parsed.key_id))
        else {
            return Err(TrustDeny::RevocationUnreadable);
        };
        let message = signed_message(&parsed);
        verify_both(
            &key.ed25519,
            &key.mldsa65,
            &message,
            &parsed.ed25519_sig,
            &parsed.mldsa_sig,
        )
        .map_err(|_| TrustDeny::RevocationUnreadable)?;
        parse_revocation_ids(artifact).map_err(|_| TrustDeny::RevocationUnreadable)
    }
}

impl<A: AuditPort> TrustVerifier for AwsLcVerifier<A> {
    fn verify(&mut self, envelope: &[u8], artifact: &[u8]) -> Result<(), TrustDeny> {
        let parsed = match parse_envelope(envelope) {
            Ok(parsed) => parsed,
            Err(err) => return self.deny(err),
        };
        let seen = match self.read_generation() {
            Ok(seen) => seen,
            Err(err) => return self.deny(err),
        };
        if parsed.generation < seen {
            return self.deny(TrustDeny::LowGeneration);
        }
        let keys = match self.trusted_keys() {
            Ok(keys) => keys,
            Err(err) => return self.deny(err),
        };
        let (ed_pub, mldsa_pub) = if parsed.kind == TrustKind::Keyset {
            if !same(&parsed.key_id, &key_id(&self.root_ed, &self.root_mldsa)) {
                return self.deny(TrustDeny::UnknownKey);
            }
            (self.root_ed, self.root_mldsa)
        } else if let Some(key) = keys
            .iter()
            .find(|key| same(&key_id(&key.ed25519, &key.mldsa65), &parsed.key_id))
        {
            (key.ed25519, key.mldsa65)
        } else {
            return self.deny(TrustDeny::UnknownKey);
        };
        if parsed.kind != TrustKind::Revocation {
            let revoked = match self.read_revoked(&keys) {
                Ok(ids) => ids,
                Err(err) => return self.deny(err),
            };
            if revoked.iter().any(|id| same(id, &parsed.key_id)) {
                return self.deny(TrustDeny::Revoked);
            }
        }
        if !same(&parsed.digest, &sha384(artifact)) {
            return self.deny(TrustDeny::DigestMismatch);
        }
        let message = signed_message(&parsed);
        if let Err(err) = verify_both(
            &ed_pub,
            &mldsa_pub,
            &message,
            &parsed.ed25519_sig,
            &parsed.mldsa_sig,
        ) {
            return self.deny(err);
        }
        if parsed.generation > seen {
            if let Err(err) = self.write_generation(parsed.generation) {
                return self.deny(err);
            }
        }
        Ok(())
    }

    fn revoke(&mut self, revoked_id: &[u8; KEY_ID_LEN]) -> Result<(), TrustDeny> {
        let keys = match self.trusted_keys() {
            Ok(keys) => keys,
            Err(err) => return self.deny(err),
        };
        let mut ids = match self.read_revoked(&keys) {
            Ok(ids) => ids,
            Err(err) => return self.deny(err),
        };
        if !ids.iter().any(|id| same(id, revoked_id)) {
            ids.push(*revoked_id);
        }
        ids.sort();
        let mut artifact = Vec::new();
        for id in &ids {
            artifact.extend_from_slice(id);
        }
        let seen = match self.read_generation() {
            Ok(seen) => seen,
            Err(err) => return self.deny(err),
        };
        let generation = seen.saturating_add(1);
        let owner_id = key_id(
            self.owner_ed.public_key().as_ref(),
            self.owner_mldsa.public_key().as_ref(),
        );
        let sealed = match seal(
            TrustKind::Revocation,
            owner_id,
            generation,
            &artifact,
            &self.owner_ed,
            &self.owner_mldsa,
        ) {
            Ok(sealed) => sealed,
            Err(err) => return self.deny(err),
        };
        if write_private(&self.revocation_path, &sealed).is_err() {
            return self.deny(TrustDeny::RevocationUnreadable);
        }
        if self.write_generation(generation).is_err() {
            return self.deny(TrustDeny::LowGeneration);
        }
        self.audit
            .append(AuditRow::trust_revoke(&self.owner_id))
            .map_err(|_| TrustDeny::AuditFailed)?;
        Ok(())
    }
}

fn seal(
    kind: TrustKind,
    key_id: [u8; KEY_ID_LEN],
    generation: u64,
    artifact: &[u8],
    ed: &Ed25519KeyPair,
    mldsa: &PqdsaKeyPair,
) -> Result<Vec<u8>, TrustDeny> {
    let mut parsed = ParsedEnvelope {
        version: 1,
        kind,
        key_id,
        generation,
        digest: sha384(artifact),
        ed25519_sig: [0u8; ED_SIG],
        mldsa_sig: [0u8; MLDSA_SIG],
    };
    let message = signed_message(&parsed);
    let ed_sig = ed.sign(&message);
    parsed.ed25519_sig.copy_from_slice(ed_sig.as_ref());
    let wrote = mldsa.sign(&message, &mut parsed.mldsa_sig).unwrap_or(0);
    if wrote != MLDSA_SIG {
        return Err(TrustDeny::MlDsa);
    }
    let mut out = encode_envelope(&parsed).to_vec();
    out.extend_from_slice(artifact);
    Ok(out)
}

fn verify_both(
    ed_pub: &[u8],
    mldsa_pub: &[u8],
    message: &[u8],
    ed_sig: &[u8],
    mldsa_sig: &[u8],
) -> Result<(), TrustDeny> {
    UnparsedPublicKey::new(&ED25519, ed_pub)
        .verify(message, ed_sig)
        .map_err(|_| TrustDeny::Ed25519)?;
    UnparsedPublicKey::new(&ML_DSA_65, mldsa_pub)
        .verify(message, mldsa_sig)
        .map_err(|_| TrustDeny::MlDsa)?;
    Ok(())
}

fn sha384(bytes: &[u8]) -> [u8; DIGEST_LEN] {
    let hashed = digest(&SHA384, bytes);
    let mut out = [0u8; DIGEST_LEN];
    out.copy_from_slice(hashed.as_ref());
    out
}

fn key_id(ed_pub: &[u8], mldsa_pub: &[u8]) -> [u8; KEY_ID_LEN] {
    let mut body = b"meldilorn.keyid.v1".to_vec();
    body.extend_from_slice(ed_pub);
    body.extend_from_slice(mldsa_pub);
    sha384(&body)
}

fn same(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (one, two) in left.iter().zip(right) {
        diff |= one ^ two;
    }
    diff == 0
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), TrustDeny> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| TrustDeny::RevocationUnreadable)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(parent)
                .map_err(|_| TrustDeny::RevocationUnreadable)?
                .permissions();
            perms.set_mode(0o700);
            let _ = fs::set_permissions(parent, perms);
        }
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| TrustDeny::RevocationUnreadable)?;
    file.write_all(bytes)
        .map_err(|_| TrustDeny::RevocationUnreadable)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{key_id, seal, sha384, AwsLcVerifier, MLDSA_PUB};
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair, PqdsaKeyPair, ML_DSA_65_SIGNING};
    use meldi_core::{
        encode_envelope, parse_envelope, AuditError, AuditPort, AuditRow, Outcome, TrustDeny,
        TrustKey, TrustKind, TrustVerifier, ENVELOPE_LEN, KEY_ID_LEN,
    };
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct MemAudit {
        rows: Rc<RefCell<Vec<AuditRow>>>,
    }

    impl AuditPort for MemAudit {
        fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
            self.rows.borrow_mut().push(row);
            Ok(())
        }
    }

    struct Fixture {
        verifier: AwsLcVerifier<MemAudit>,
        rows: Rc<RefCell<Vec<AuditRow>>>,
        artifact: Vec<u8>,
        envelope: Vec<u8>,
        leaf_id: [u8; KEY_ID_LEN],
        dir: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture() -> Fixture {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("meldi-trust-{nanos}-{n}"));
        fs::create_dir_all(&dir).expect("dir");
        let root_ed = Ed25519KeyPair::generate().expect("root ed");
        let root_mldsa = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).expect("root mldsa");
        let leaf_ed = Ed25519KeyPair::generate().expect("leaf ed");
        let leaf_mldsa = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).expect("leaf mldsa");
        let root_ed_pub = root_ed.public_key().as_ref().to_vec();
        let root_mldsa_pub = copy_pub(root_mldsa.public_key().as_ref());
        let leaf_ed_pub = copy32(leaf_ed.public_key().as_ref());
        let leaf_mldsa_pub = copy_pub(leaf_mldsa.public_key().as_ref());
        let leaf = TrustKey {
            ed25519: leaf_ed_pub,
            mldsa65: leaf_mldsa_pub,
        };
        let owner = TrustKey {
            ed25519: copy32(root_ed_pub.as_slice()),
            mldsa65: root_mldsa_pub,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&2u16.to_be_bytes());
        for key in [&owner, &leaf] {
            body.extend_from_slice(&key.ed25519);
            body.extend_from_slice(&key.mldsa65);
        }
        let root_id = key_id(&owner.ed25519, &owner.mldsa65);
        let keyset =
            seal(TrustKind::Keyset, root_id, 1, &body, &root_ed, &root_mldsa).expect("keyset");
        let artifact = b"plugin-bytes".to_vec();
        let leaf_id = key_id(&leaf.ed25519, &leaf.mldsa65);
        let plugin = seal(
            TrustKind::Plugin,
            leaf_id,
            2,
            &artifact,
            &leaf_ed,
            &leaf_mldsa,
        )
        .expect("plugin");
        let rows = Rc::new(RefCell::new(Vec::new()));
        let verifier = AwsLcVerifier::new(super::TrustParts {
            root_ed: owner.ed25519,
            root_mldsa: owner.mldsa65,
            keyset_artifact: body,
            keyset_envelope: keyset[..ENVELOPE_LEN].to_vec(),
            revocation_path: dir.join("revocation"),
            generation_path: dir.join("generation"),
            owner_ed: root_ed,
            owner_mldsa: root_mldsa,
            owner_id: "owner-1".to_string(),
            audit: MemAudit {
                rows: Rc::clone(&rows),
            },
        });
        Fixture {
            verifier,
            rows,
            artifact,
            envelope: plugin[..ENVELOPE_LEN].to_vec(),
            leaf_id,
            dir,
        }
    }

    fn copy32(bytes: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        out.copy_from_slice(bytes);
        out
    }

    fn copy_pub(bytes: &[u8]) -> [u8; MLDSA_PUB] {
        let mut out = [0u8; MLDSA_PUB];
        out.copy_from_slice(bytes);
        out
    }

    fn assert_one_deny(rows: &Rc<RefCell<Vec<AuditRow>>>) {
        let rows = rows.borrow();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].outcome(), Outcome::Deny);
        assert_eq!(rows[0].action(), "trust-deny");
    }

    #[test]
    fn a_real_pair_round_trip_verifies() {
        let mut fix = fixture();
        fix.verifier
            .verify(&fix.envelope, &fix.artifact)
            .expect("verify");
        assert!(fix.rows.borrow().is_empty());
        let mode = fs::metadata(fix.dir.join("generation"))
            .expect("gen")
            .permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
        let _ = mode;
    }

    #[test]
    fn no_signature_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        for byte in &mut envelope[111..] {
            *byte = 0;
        }
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("sig");
        assert_eq!(err, TrustDeny::Ed25519);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn ed25519_only_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        for byte in &mut envelope[175..] {
            *byte = 0;
        }
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("mldsa");
        assert_eq!(err, TrustDeny::MlDsa);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn mldsa_only_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        for byte in &mut envelope[111..175] {
            *byte = 0;
        }
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("ed");
        assert_eq!(err, TrustDeny::Ed25519);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_swapped_kind_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[5] = TrustKind::Manifest.as_byte();
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("kind");
        assert_eq!(err, TrustDeny::Ed25519);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_flipped_digest_bit_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[63] ^= 0x01;
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("digest");
        assert_eq!(err, TrustDeny::DigestMismatch);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn an_unknown_key_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[6] ^= 0x01;
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("key");
        assert_eq!(err, TrustDeny::UnknownKey);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_revoked_key_is_deny() {
        let mut fix = fixture();
        fix.verifier.revoke(&fix.leaf_id).expect("revoke");
        assert_eq!(fix.rows.borrow().len(), 1);
        assert_eq!(fix.rows.borrow()[0].action(), "trust-revoke");
        fix.rows.borrow_mut().clear();
        let err = fix
            .verifier
            .verify(&fix.envelope, &fix.artifact)
            .expect_err("revoked");
        assert_eq!(err, TrustDeny::Revoked);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_lower_generation_is_deny() {
        let mut fix = fixture();
        fs::write(fix.dir.join("generation"), 5u64.to_be_bytes()).expect("gen");
        let err = fix
            .verifier
            .verify(&fix.envelope, &fix.artifact)
            .expect_err("gen");
        assert_eq!(err, TrustDeny::LowGeneration);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_trailing_byte_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope.push(0);
        let err = fix
            .verifier
            .verify(&envelope, &fix.artifact)
            .expect_err("trail");
        assert_eq!(err, TrustDeny::BadEnvelope);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn a_short_signature_is_deny() {
        let mut fix = fixture();
        let envelope = &fix.envelope[..ENVELOPE_LEN - 1];
        let err = fix
            .verifier
            .verify(envelope, &fix.artifact)
            .expect_err("short");
        assert_eq!(err, TrustDeny::BadEnvelope);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn an_unreadable_revocation_file_is_deny() {
        let mut fix = fixture();
        fs::create_dir(fix.dir.join("revocation")).expect("dir");
        let err = fix
            .verifier
            .verify(&fix.envelope, &fix.artifact)
            .expect_err("list");
        assert_eq!(err, TrustDeny::RevocationUnreadable);
        assert_one_deny(&fix.rows);
    }

    #[test]
    fn sha384_is_the_only_digest_width() {
        assert_eq!(sha384(b"artifact").len(), 48);
        let _ = parse_check();
    }

    fn parse_check() -> ParsedGuard {
        let parsed = parse_envelope(&{
            let mut raw = vec![0u8; ENVELOPE_LEN];
            raw[0..4].copy_from_slice(b"MLTR");
            raw[4] = 1;
            raw[5] = 1;
            raw[62] = 1;
            raw
        })
        .expect("shape");
        let _ = encode_envelope(&parsed);
        ParsedGuard
    }

    struct ParsedGuard;
}
