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
    pub version: u8,
    pub kind: TrustKind,
    pub key_id: [u8; KEY_ID_LEN],
    pub generation: u64,
    pub digest: [u8; DIGEST_LEN],
    pub ed25519_sig: [u8; ED25519_SIG_LEN],
    pub mldsa_sig: [u8; MLDSA65_SIG_LEN],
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

/// The adapter verifies one envelope. The core does not hold a key.
pub trait TrustVerifier {
    fn verify(&mut self, envelope: &[u8], artifact: &[u8]) -> Result<(), TrustDeny>;
    fn revoke(&mut self, key_id: &[u8; KEY_ID_LEN]) -> Result<(), TrustDeny>;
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

/// Build an envelope. The caller supplies the signatures.
pub fn encode_envelope(envelope: &ParsedEnvelope) -> [u8; ENVELOPE_LEN] {
    let mut out = [0u8; ENVELOPE_LEN];
    out[0..4].copy_from_slice(b"MLTR");
    out[4] = envelope.version;
    out[5] = envelope.kind.as_byte();
    out[6..54].copy_from_slice(&envelope.key_id);
    out[54..62].copy_from_slice(&envelope.generation.to_be_bytes());
    out[62] = 1;
    out[63..111].copy_from_slice(&envelope.digest);
    out[111..175].copy_from_slice(&envelope.ed25519_sig);
    out[175..ENVELOPE_LEN].copy_from_slice(&envelope.mldsa_sig);
    out
}

/// A keyset body is a big-endian count and then raw public keys.
pub fn parse_keyset(body: &[u8]) -> Result<Vec<TrustKey>, TrustDeny> {
    if body.len() < 2 {
        return Err(TrustDeny::BadEnvelope);
    }
    let count = u16::from_be_bytes([body[0], body[1]]) as usize;
    let entry = ED25519_PUB_LEN + MLDSA65_PUB_LEN;
    if body.len() != 2 + count * entry {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut keys = Vec::with_capacity(count);
    for index in 0..count {
        let start = 2 + index * entry;
        let mut ed25519 = [0u8; ED25519_PUB_LEN];
        ed25519.copy_from_slice(&body[start..start + ED25519_PUB_LEN]);
        let mut mldsa65 = [0u8; MLDSA65_PUB_LEN];
        mldsa65.copy_from_slice(&body[start + ED25519_PUB_LEN..start + entry]);
        keys.push(TrustKey { ed25519, mldsa65 });
    }
    Ok(keys)
}

/// The revocation body is the sorted key ids, each 48 bytes.
pub fn parse_revocation_ids(body: &[u8]) -> Result<Vec<[u8; KEY_ID_LEN]>, TrustDeny> {
    if !body.len().is_multiple_of(KEY_ID_LEN) {
        return Err(TrustDeny::BadEnvelope);
    }
    let mut ids = Vec::new();
    for chunk in body.chunks(KEY_ID_LEN) {
        let mut id = [0u8; KEY_ID_LEN];
        id.copy_from_slice(chunk);
        ids.push(id);
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::{parse_envelope, TrustDeny, ENVELOPE_LEN};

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
}
