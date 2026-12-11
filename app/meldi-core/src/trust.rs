// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Trust envelope v1. This module parses bytes. It does not sign.
//! The crypto adapter verifies the signatures. This module does not listen.

/// Exact envelope length. Magic through the ML-DSA-65 signature.
pub const ENVELOPE_LEN: usize = 3484;

/// SHA-384 length. The key id and the artifact digest use this length.
pub const KEY_ID_LEN: usize = 48;

/// SHA-384 length. Same width as the key id.
pub const DIGEST_LEN: usize = 48;

const ED25519_SIG_LEN: usize = 64;
const MLDSA65_SIG_LEN: usize = 3309;
const ED25519_PUB_LEN: usize = 32;
const MLDSA65_PUB_LEN: usize = 1952;

/// What the envelope covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustKind {
    Plugin,
    Manifest,
    Keyset,
    Revocation,
}

/// Name used by `TrustVerifier::verify`.
pub type EnvelopeKind = TrustKind;

impl TrustKind {
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Plugin),
            2 => Some(Self::Manifest),
            3 => Some(Self::Keyset),
            4 => Some(Self::Revocation),
            _ => None,
        }
    }

    pub fn as_byte(self) -> u8 {
        match self {
            Self::Plugin => 1,
            Self::Manifest => 2,
            Self::Keyset => 3,
            Self::Revocation => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Plugin => "plugin",
            Self::Manifest => "manifest",
            Self::Keyset => "keyset",
            Self::Revocation => "revocation",
        }
    }
}

/// One parsed envelope. The bytes are fixed width.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedEnvelope {
    version: u8,
    kind: TrustKind,
    key_id: [u8; KEY_ID_LEN],
    generation: u64,
    digest: [u8; DIGEST_LEN],
    ed25519_sig: [u8; ED25519_SIG_LEN],
    mldsa_sig: [u8; MLDSA65_SIG_LEN],
}

impl ParsedEnvelope {
    pub fn kind(&self) -> TrustKind {
        self.kind
    }

    pub fn key_id(&self) -> &[u8; KEY_ID_LEN] {
        &self.key_id
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn digest(&self) -> &[u8; DIGEST_LEN] {
        &self.digest
    }

    pub fn ed25519_sig(&self) -> &[u8; ED25519_SIG_LEN] {
        &self.ed25519_sig
    }

    pub fn mldsa_sig(&self) -> &[u8; MLDSA65_SIG_LEN] {
        &self.mldsa_sig
    }

    /// Build an envelope from checked parts. The caller supplies the signatures.
    pub fn from_parts(
        kind: TrustKind,
        key_id: [u8; KEY_ID_LEN],
        generation: u64,
        digest: [u8; DIGEST_LEN],
        ed25519_sig: &[u8],
        mldsa_sig: &[u8],
    ) -> Result<Self, TrustDeny> {
        if ed25519_sig.len() != ED25519_SIG_LEN || mldsa_sig.len() != MLDSA65_SIG_LEN {
            return Err(TrustDeny::BadEnvelope);
        }
        let mut ed = [0u8; ED25519_SIG_LEN];
        let mut mldsa = [0u8; MLDSA65_SIG_LEN];
        ed.copy_from_slice(ed25519_sig);
        mldsa.copy_from_slice(mldsa_sig);
        Ok(Self {
            version: 1,
            kind,
            key_id,
            generation,
            digest,
            ed25519_sig: ed,
            mldsa_sig: mldsa,
        })
    }

    pub fn to_bytes(&self) -> [u8; ENVELOPE_LEN] {
        let mut out = [0u8; ENVELOPE_LEN];
        out[0..4].copy_from_slice(b"MLTR");
        out[4] = self.version;
        out[5] = self.kind.as_byte();
        out[6..54].copy_from_slice(&self.key_id);
        out[54..62].copy_from_slice(&self.generation.to_be_bytes());
        out[62] = 1;
        out[63..111].copy_from_slice(&self.digest);
        out[111..175].copy_from_slice(&self.ed25519_sig);
        out[175..ENVELOPE_LEN].copy_from_slice(&self.mldsa_sig);
        out
    }
}

/// Why a trust check failed. The text is fixed. It holds no key and no path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustDeny {
    BadEnvelope,
    BadVersion,
    BadKind,
    UnknownKey,
    Revoked,
    LowGeneration,
    DigestMismatch,
    Ed25519,
    MlDsa,
    RevocationUnreadable,
    AuditFailed,
    StateUnreadable,
    StateWriteFailed,
}

impl TrustDeny {
    /// Fixed audit label. It holds no raw bytes.
    pub fn label(self) -> &'static str {
        match self {
            Self::BadEnvelope => "trust-deny-bad-envelope",
            Self::BadVersion => "trust-deny-bad-version",
            Self::BadKind => "trust-deny-bad-kind",
            Self::UnknownKey => "trust-deny-unknown-key",
            Self::Revoked => "trust-deny-revoked",
            Self::LowGeneration => "trust-deny-low-generation",
            Self::DigestMismatch => "trust-deny-digest",
            Self::Ed25519 => "trust-deny-ed25519",
            Self::MlDsa => "trust-deny-ml-dsa-65",
            Self::RevocationUnreadable => "trust-deny-revocation-unreadable",
            Self::AuditFailed => "trust-deny-audit-failed",
            Self::StateUnreadable => "trust-deny-state-unreadable",
            Self::StateWriteFailed => "trust-deny-state-write-failed",
        }
    }
}

impl std::fmt::Display for TrustDeny {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::BadEnvelope => "the trust envelope is not valid",
            Self::BadVersion => "the trust version is not supported",
            Self::BadKind => "the trust kind is not supported",
            Self::UnknownKey => "the trust key is not pinned",
            Self::Revoked => "the trust key is revoked",
            Self::LowGeneration => "the trust generation is too low",
            Self::DigestMismatch => "the trust digest does not match",
            Self::Ed25519 => "the ed25519 signature failed",
            Self::MlDsa => "the ml-dsa-65 signature failed",
            Self::RevocationUnreadable => "the revocation list is unreadable",
            Self::AuditFailed => "the trust audit row was not stored",
            Self::StateUnreadable => "the trust state file is unreadable",
            Self::StateWriteFailed => "the trust state file was not stored",
        };
        f.write_str(text)
    }
}

/// One public key pair inside a keyset body.
#[derive(Clone, PartialEq, Eq)]
pub struct TrustKey {
    pub ed25519: [u8; ED25519_PUB_LEN],
    pub mldsa65: [u8; MLDSA65_PUB_LEN],
}

/// Signs one message. The verifier does not keep the private key.
pub trait TrustSigner {
    fn signer_key_id(&self) -> [u8; KEY_ID_LEN];
    fn sign(&self, message: &[u8]) -> Result<(Vec<u8>, Vec<u8>), TrustDeny>;
}

/// The adapter verifies one envelope. The core does not hold a key.
pub trait TrustVerifier {
    fn verify(
        &mut self,
        expected_kind: EnvelopeKind,
        envelope: &[u8],
        artifact: &[u8],
    ) -> Result<(), TrustDeny>;

    /// Load a revocation list. `verify` does not do this.
    fn ingest_revocation(&mut self, envelope: &[u8], artifact: &[u8]) -> Result<(), TrustDeny>;

    fn revoke(
        &mut self,
        signer: &dyn TrustSigner,
        key_id: &[u8; KEY_ID_LEN],
    ) -> Result<(), TrustDeny>;
}

/// Parse one v1 envelope. The length must be exact.
pub fn parse_envelope(bytes: &[u8]) -> Result<ParsedEnvelope, TrustDeny> {
    if bytes.len() != ENVELOPE_LEN {
        return Err(TrustDeny::BadEnvelope);
    }
    if &bytes[0..4] != b"MLTR" {
        return Err(TrustDeny::BadEnvelope);
    }
    let version = bytes[4];
    if version != 1 {
        return Err(TrustDeny::BadVersion);
    }
    let kind = TrustKind::from_byte(bytes[5]).ok_or(TrustDeny::BadKind)?;
    let mut key_id = [0u8; KEY_ID_LEN];
    key_id.copy_from_slice(&bytes[6..54]);
    let mut generation_bytes = [0u8; 8];
    generation_bytes.copy_from_slice(&bytes[54..62]);
    let generation = u64::from_be_bytes(generation_bytes);
    if bytes[62] != 1 {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut digest = [0u8; DIGEST_LEN];
    digest.copy_from_slice(&bytes[63..111]);
    let mut ed25519_sig = [0u8; ED25519_SIG_LEN];
    ed25519_sig.copy_from_slice(&bytes[111..175]);
    let mut mldsa_sig = [0u8; MLDSA65_SIG_LEN];
    mldsa_sig.copy_from_slice(&bytes[175..ENVELOPE_LEN]);
    Ok(ParsedEnvelope {
        version,
        kind,
        key_id,
        generation,
        digest,
        ed25519_sig,
        mldsa_sig,
    })
}

/// The bytes both signatures cover.
pub fn signed_message(envelope: &ParsedEnvelope) -> Vec<u8> {
    let mut message = format!("meldilorn.trust.v1.{}", envelope.kind.name()).into_bytes();
    message.push(0);
    message.push(envelope.version);
    message.extend_from_slice(&envelope.key_id);
    message.extend_from_slice(&envelope.generation.to_be_bytes());
    message.push(1);
    message.extend_from_slice(&envelope.digest);
    message
}

/// One pinned keyset. The minimum revocation generation is signed with the keys.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedKeyset {
    pub keys: Vec<TrustKey>,
    pub min_revocation_generation: u64,
}

/// A keyset body is a big-endian count, a minimum revocation generation, then raw public keys.
/// An empty set is rejected. A repeated key is rejected.
pub fn parse_keyset(body: &[u8]) -> Result<ParsedKeyset, TrustDeny> {
    if body.len() < 10 {
        return Err(TrustDeny::BadEnvelope);
    }
    let count = u16::from_be_bytes([body[0], body[1]]) as usize;
    if count == 0 {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut floor_bytes = [0u8; 8];
    floor_bytes.copy_from_slice(&body[2..10]);
    let min_revocation_generation = u64::from_be_bytes(floor_bytes);
    let entry = ED25519_PUB_LEN + MLDSA65_PUB_LEN;
    if body.len() != 10 + count * entry {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut keys = Vec::with_capacity(count);
    for index in 0..count {
        let start = 10 + index * entry;
        let mut ed25519 = [0u8; ED25519_PUB_LEN];
        ed25519.copy_from_slice(&body[start..start + ED25519_PUB_LEN]);
        let mut mldsa65 = [0u8; MLDSA65_PUB_LEN];
        mldsa65.copy_from_slice(&body[start + ED25519_PUB_LEN..start + entry]);
        let key = TrustKey { ed25519, mldsa65 };
        if keys.iter().any(|have: &TrustKey| have == &key) {
            return Err(TrustDeny::BadEnvelope);
        }
        keys.push(key);
    }
    Ok(ParsedKeyset {
        keys,
        min_revocation_generation,
    })
}

/// The revocation body is strictly sorted unique key ids, each 48 bytes.
pub fn parse_revocation_ids(body: &[u8]) -> Result<Vec<[u8; KEY_ID_LEN]>, TrustDeny> {
    if !body.len().is_multiple_of(KEY_ID_LEN) {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut ids = Vec::new();
    for chunk in body.chunks(KEY_ID_LEN) {
        let mut id = [0u8; KEY_ID_LEN];
        id.copy_from_slice(chunk);
        if ids
            .last()
            .is_some_and(|prev: &[u8; KEY_ID_LEN]| *prev >= id)
        {
            return Err(TrustDeny::BadEnvelope);
        }
        ids.push(id);
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::{
        parse_envelope, parse_keyset, parse_revocation_ids, TrustDeny, TrustKey, ENVELOPE_LEN,
    };

    fn shaped(version: u8, kind: u8, digest_alg: u8) -> Vec<u8> {
        let mut raw = vec![0u8; ENVELOPE_LEN];
        raw[0..4].copy_from_slice(b"MLTR");
        raw[4] = version;
        raw[5] = kind;
        raw[62] = digest_alg;
        raw
    }

    #[test]
    fn a_short_envelope_fails_closed() {
        match parse_envelope(&[0u8; 10]) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_trailing_byte_fails_closed() {
        let mut bytes = vec![0u8; ENVELOPE_LEN + 1];
        bytes[0..4].copy_from_slice(b"MLTR");
        match parse_envelope(&bytes) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_bad_version_fails_closed() {
        match parse_envelope(&shaped(2, 1, 1)) {
            Err(TrustDeny::BadVersion) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_bad_kind_fails_closed() {
        match parse_envelope(&shaped(1, 9, 1)) {
            Err(TrustDeny::BadKind) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_digest_byte_other_than_sha384_fails_closed() {
        match parse_envelope(&shaped(1, 1, 2)) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    fn one_key(mark: u8) -> TrustKey {
        let mut ed25519 = [0u8; 32];
        let mut mldsa65 = [0u8; 1952];
        ed25519[0] = mark;
        mldsa65[0] = mark;
        TrustKey { ed25519, mldsa65 }
    }

    fn keyset_body(keys: &[TrustKey]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&(keys.len() as u16).to_be_bytes());
        body.extend_from_slice(&0u64.to_be_bytes());
        for key in keys {
            body.extend_from_slice(&key.ed25519);
            body.extend_from_slice(&key.mldsa65);
        }
        body
    }

    #[test]
    fn an_empty_keyset_fails_closed() {
        match parse_keyset(&[0, 0]) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_duplicate_key_fails_closed() {
        let key = one_key(1);
        match parse_keyset(&keyset_body(&[key.clone(), key])) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn a_short_keyset_fails_closed() {
        match parse_keyset(&[0, 1, 0]) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
    }

    #[test]
    fn revocation_ids_must_be_strictly_sorted() {
        let low = [0u8; 48];
        let mut high = [0u8; 48];
        high[0] = 1;
        let mut body = Vec::new();
        body.extend_from_slice(&high);
        body.extend_from_slice(&low);
        match parse_revocation_ids(&body) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
        body.clear();
        body.extend_from_slice(&low);
        body.extend_from_slice(&low);
        match parse_revocation_ids(&body) {
            Err(TrustDeny::BadEnvelope) => {}
            Err(err) => panic!("{err}"),
            Ok(_) => panic!("accepted"),
        }
        body.clear();
        body.extend_from_slice(&low);
        body.extend_from_slice(&high);
        assert!(parse_revocation_ids(&body).is_ok());
    }
}
