// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Built-in trust verifier. It uses aws-lc-rs 1.19.0.
//! Hashes are SHA-384 only. This module does not listen.
//!
//! A revocation list is written first. The revocation generation counter is
//! written second. The counter is the commit. A reader accepts a list only
//! when its generation equals the counter. A lower generation is denied.
//! A higher generation is not live until the counter stores it.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{digest, SHA384};
use aws_lc_rs::signature::{
    Ed25519KeyPair, KeyPair, PqdsaKeyPair, UnparsedPublicKey, ED25519, ML_DSA_65,
};
use meldi_core::{
    parse_envelope, parse_keyset, parse_revocation_ids, signed_message, AuditPort, AuditRow,
    ParsedEnvelope, TrustDeny, TrustKey, TrustKind, TrustSigner, TrustVerifier, DIGEST_LEN,
    ENVELOPE_LEN, KEY_ID_LEN,
};

const ED_PUB: usize = 32;
const MLDSA_PUB: usize = 1952;
const ED_SIG: usize = 64;
const MLDSA_SIG: usize = 3309;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "x86_64", target_arch = "x86")
))]
const O_NOFOLLOW: i32 = 0o400000;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
const O_NOFOLLOW: i32 = 0o100000;

#[cfg(target_os = "macos")]
const O_NOFOLLOW: i32 = 0x100;

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
const O_NONBLOCK: i32 = 0o4000;

#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x4;

/// Paths for the revocation list, its generation counter, and artifact generations.
pub struct TrustPaths {
    pub revocation: PathBuf,
    pub revocation_generation: PathBuf,
    pub artifact_generations: PathBuf,
}

/// Public inputs for one verifier. Fields stay private. No private key is stored.
pub struct TrustParts<A> {
    root_ed: [u8; ED_PUB],
    root_mldsa: [u8; MLDSA_PUB],
    keyset_artifact: Vec<u8>,
    keyset_envelope: Vec<u8>,
    paths: TrustPaths,
    owner_id: String,
    audit: A,
}

impl<A> TrustParts<A> {
    pub fn new(
        root: TrustKey,
        keyset_artifact: Vec<u8>,
        keyset_envelope: Vec<u8>,
        paths: TrustPaths,
        owner_id: String,
        audit: A,
    ) -> Self {
        Self {
            root_ed: root.ed25519,
            root_mldsa: root.mldsa65,
            keyset_artifact,
            keyset_envelope,
            paths,
            owner_id,
            audit,
        }
    }
}

/// Host verifier. It does not hold a private key.
pub struct AwsLcVerifier<A> {
    root_ed: [u8; ED_PUB],
    root_mldsa: [u8; MLDSA_PUB],
    keyset_artifact: Vec<u8>,
    keyset_envelope: Vec<u8>,
    paths: TrustPaths,
    owner_id: String,
    audit: A,
}

/// Signs with Ed25519 and ML-DSA-65. Load it only for a revoke.
pub struct AwsLcSigner {
    ed: Ed25519KeyPair,
    mldsa: PqdsaKeyPair,
    key_id: [u8; KEY_ID_LEN],
}

impl AwsLcSigner {
    pub fn from_pairs(ed: Ed25519KeyPair, mldsa: PqdsaKeyPair) -> Self {
        let key_id = key_id(ed.public_key().as_ref(), mldsa.public_key().as_ref());
        Self { ed, mldsa, key_id }
    }
}

impl TrustSigner for AwsLcSigner {
    fn signer_key_id(&self) -> [u8; KEY_ID_LEN] {
        self.key_id
    }

    fn sign(&self, message: &[u8]) -> Result<(Vec<u8>, Vec<u8>), TrustDeny> {
        let ed_sig = self.ed.sign(message);
        let mut mldsa_sig = vec![0u8; MLDSA_SIG];
        let wrote = self.mldsa.sign(message, &mut mldsa_sig).unwrap_or(0);
        if wrote != MLDSA_SIG || ed_sig.as_ref().len() != ED_SIG {
            return Err(TrustDeny::MlDsa);
        }
        Ok((ed_sig.as_ref().to_vec(), mldsa_sig))
    }
}

impl<A: AuditPort> AwsLcVerifier<A> {
    /// Rejects a verifier whose root key is absent from the pinned keyset.
    pub fn new(parts: TrustParts<A>) -> Result<Self, TrustDeny> {
        let verifier = Self {
            root_ed: parts.root_ed,
            root_mldsa: parts.root_mldsa,
            keyset_artifact: parts.keyset_artifact,
            keyset_envelope: parts.keyset_envelope,
            paths: parts.paths,
            owner_id: parts.owner_id,
            audit: parts.audit,
        };
        let keys = verifier.trusted_keys()?;
        let root = verifier.root_id();
        if !keys
            .iter()
            .any(|key| same(&key_id(&key.ed25519, &key.mldsa65), &root))
        {
            return Err(TrustDeny::UnknownKey);
        }
        Ok(verifier)
    }

    fn root_id(&self) -> [u8; KEY_ID_LEN] {
        key_id(&self.root_ed, &self.root_mldsa)
    }

    fn deny(&mut self, reason: TrustDeny) -> Result<(), TrustDeny> {
        self.audit
            .append(AuditRow::trust_deny(&self.owner_id, reason))
            .map_err(|_| TrustDeny::AuditFailed)?;
        Err(reason)
    }

    fn trusted_keys(&self) -> Result<Vec<TrustKey>, TrustDeny> {
        let parsed = parse_envelope(&self.keyset_envelope)?;
        if parsed.kind() != TrustKind::Keyset {
            return Err(TrustDeny::BadKind);
        }
        if !same(parsed.key_id(), &self.root_id()) {
            return Err(TrustDeny::UnknownKey);
        }
        if !same(parsed.digest(), &sha384(&self.keyset_artifact)) {
            return Err(TrustDeny::DigestMismatch);
        }
        let message = signed_message(&parsed);
        verify_both(
            &self.root_ed,
            &self.root_mldsa,
            &message,
            parsed.ed25519_sig(),
            parsed.mldsa_sig(),
        )?;
        Ok(parse_keyset(&self.keyset_artifact)?.keys)
    }

    fn artifact_gen_path(&self, key_id: &[u8; KEY_ID_LEN], kind: TrustKind) -> PathBuf {
        self.paths
            .artifact_generations
            .join(format!("{}-{}", hex_id(key_id), kind.as_byte()))
    }

    fn read_u64(&self, path: &Path) -> Result<Option<u64>, TrustDeny> {
        match read_checked(path, TrustDeny::StateUnreadable)? {
            None => Ok(None),
            Some(bytes) if bytes.len() == 8 => {
                let mut wide = [0u8; 8];
                wide.copy_from_slice(&bytes);
                Ok(Some(u64::from_be_bytes(wide)))
            }
            Some(_) => Err(TrustDeny::StateUnreadable),
        }
    }

    fn read_artifact_generation(
        &self,
        key_id: &[u8; KEY_ID_LEN],
        kind: TrustKind,
    ) -> Result<u64, TrustDeny> {
        Ok(self
            .read_u64(&self.artifact_gen_path(key_id, kind))?
            .unwrap_or(0))
    }

    fn write_artifact_generation(
        &self,
        key_id: &[u8; KEY_ID_LEN],
        kind: TrustKind,
        generation: u64,
    ) -> Result<(), TrustDeny> {
        write_private_atomic(
            &self.artifact_gen_path(key_id, kind),
            &generation.to_be_bytes(),
        )
    }

    fn revocation_counter(&self) -> Result<(bool, u64), TrustDeny> {
        match self.read_u64(&self.paths.revocation_generation)? {
            None => Ok((false, 0)),
            Some(value) => Ok((true, value)),
        }
    }

    /// Read the persisted list. Equal generation is the recorded state.
    /// A lower generation is denied. A higher generation is not live yet.
    fn read_revoked(&self) -> Result<Vec<[u8; KEY_ID_LEN]>, TrustDeny> {
        let floor = parse_keyset(&self.keyset_artifact)?.min_revocation_generation;
        let (recorded, stored) = self.revocation_counter()?;
        if recorded && stored < floor {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let Some(bytes) = read_checked(&self.paths.revocation, TrustDeny::RevocationUnreadable)?
        else {
            if recorded || stored > 0 || floor > 0 {
                return Err(TrustDeny::RevocationUnreadable);
            }
            return Ok(Vec::new());
        };
        let (parsed, ids) = self.parse_revocation_bytes(&bytes)?;
        if !recorded && parsed.generation() < floor {
            return Err(TrustDeny::LowGeneration);
        }
        if parsed.generation() < floor {
            return Err(TrustDeny::LowGeneration);
        }
        if parsed.generation() < stored {
            return Err(TrustDeny::LowGeneration);
        }
        if parsed.generation() != stored {
            return Err(TrustDeny::RevocationUnreadable);
        }
        Ok(ids)
    }

    fn parse_revocation_bytes(
        &self,
        bytes: &[u8],
    ) -> Result<(ParsedEnvelope, Vec<[u8; KEY_ID_LEN]>), TrustDeny> {
        if bytes.len() < ENVELOPE_LEN {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let parsed =
            parse_envelope(&bytes[..ENVELOPE_LEN]).map_err(|_| TrustDeny::RevocationUnreadable)?;
        if parsed.kind() != TrustKind::Revocation {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let artifact = &bytes[ENVELOPE_LEN..];
        if !same(parsed.digest(), &sha384(artifact)) {
            return Err(TrustDeny::RevocationUnreadable);
        }
        if !same(parsed.key_id(), &self.root_id()) {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let ids = parse_revocation_ids(artifact).map_err(|_| TrustDeny::RevocationUnreadable)?;
        if ids.iter().any(|id| same(id, parsed.key_id())) {
            return Err(TrustDeny::RevocationUnreadable);
        }
        let message = signed_message(&parsed);
        verify_both(
            &self.root_ed,
            &self.root_mldsa,
            &message,
            parsed.ed25519_sig(),
            parsed.mldsa_sig(),
        )
        .map_err(|_| TrustDeny::RevocationUnreadable)?;
        Ok((parsed, ids))
    }

    fn lookup(
        &self,
        keys: &[TrustKey],
        id: &[u8; KEY_ID_LEN],
    ) -> Result<([u8; ED_PUB], [u8; MLDSA_PUB]), TrustDeny> {
        if same(id, &self.root_id()) {
            return Ok((self.root_ed, self.root_mldsa));
        }
        keys.iter()
            .find(|key| same(&key_id(&key.ed25519, &key.mldsa65), id))
            .map(|key| (key.ed25519, key.mldsa65))
            .ok_or(TrustDeny::UnknownKey)
    }

    fn check_artifact(
        &mut self,
        parsed: &ParsedEnvelope,
        artifact: &[u8],
    ) -> Result<(), TrustDeny> {
        if parsed.kind() == TrustKind::Keyset && !same(parsed.key_id(), &self.root_id()) {
            return Err(TrustDeny::UnknownKey);
        }
        let keys = self.trusted_keys()?;
        let (ed_pub, mldsa_pub) = self.lookup(&keys, parsed.key_id())?;
        let ed_pub = ed_pub.as_slice();
        let mldsa_pub = mldsa_pub.as_slice();
        let revoked = self.read_revoked()?;
        if revoked.iter().any(|id| same(id, parsed.key_id())) {
            return Err(TrustDeny::Revoked);
        }
        let seen = self.read_artifact_generation(parsed.key_id(), parsed.kind())?;
        if parsed.generation() < seen {
            return Err(TrustDeny::LowGeneration);
        }
        if !same(parsed.digest(), &sha384(artifact)) {
            return Err(TrustDeny::DigestMismatch);
        }
        let message = signed_message(parsed);
        verify_both(
            ed_pub,
            mldsa_pub,
            &message,
            parsed.ed25519_sig(),
            parsed.mldsa_sig(),
        )?;
        if parsed.generation() > seen {
            self.write_artifact_generation(parsed.key_id(), parsed.kind(), parsed.generation())?;
        }
        Ok(())
    }

    /// List file first, then the generation counter. The counter is the commit.
    fn commit_revocation(&self, bytes: &[u8], generation: u64) -> Result<(), TrustDeny> {
        write_private_atomic(&self.paths.revocation, bytes)?;
        write_private_atomic(&self.paths.revocation_generation, &generation.to_be_bytes())
    }
}

impl<A: AuditPort> TrustVerifier for AwsLcVerifier<A> {
    fn verify(
        &mut self,
        expected_kind: TrustKind,
        envelope: &[u8],
        artifact: &[u8],
    ) -> Result<(), TrustDeny> {
        if expected_kind == TrustKind::Revocation {
            return self.deny(TrustDeny::BadKind);
        }
        let parsed = match parse_envelope(envelope) {
            Ok(parsed) => parsed,
            Err(err) => return self.deny(err),
        };
        if parsed.kind() != expected_kind {
            return self.deny(TrustDeny::BadKind);
        }
        match self.check_artifact(&parsed, artifact) {
            Ok(()) => Ok(()),
            Err(err) => self.deny(err),
        }
    }

    fn ingest_revocation(&mut self, envelope: &[u8], artifact: &[u8]) -> Result<(), TrustDeny> {
        let result = self.accept_revocation(envelope, artifact);
        match result {
            Ok(()) => Ok(()),
            Err(err) => self.deny(err),
        }
    }

    fn revoke(
        &mut self,
        signer: &dyn TrustSigner,
        revoked_id: &[u8; KEY_ID_LEN],
    ) -> Result<(), TrustDeny> {
        if !same(&signer.signer_key_id(), &self.root_id()) {
            return self.deny(TrustDeny::UnknownKey);
        }
        let mut ids = match self.read_revoked() {
            Ok(ids) => ids,
            Err(err) => return self.deny(err),
        };
        if ids.iter().any(|id| same(id, &signer.signer_key_id())) {
            return self.deny(TrustDeny::Revoked);
        }
        if !ids.iter().any(|id| same(id, revoked_id)) {
            ids.push(*revoked_id);
        }
        ids.sort();
        if ids.iter().any(|id| same(id, &signer.signer_key_id())) {
            return self.deny(TrustDeny::Revoked);
        }
        let artifact = ids_bytes(&ids);
        let (_recorded, stored) = match self.revocation_counter() {
            Ok(counter) => counter,
            Err(err) => return self.deny(err),
        };
        let Some(generation) = stored.checked_add(1) else {
            return self.deny(TrustDeny::LowGeneration);
        };
        let sealed = match seal(generation, &artifact, signer) {
            Ok(sealed) => sealed,
            Err(err) => return self.deny(err),
        };
        if let Err(err) = self.commit_revocation(&sealed, generation) {
            return self.deny(err);
        }
        self.audit
            .append(AuditRow::trust_revoke(&self.owner_id))
            .map_err(|_| TrustDeny::AuditFailed)?;
        Ok(())
    }
}

impl<A: AuditPort> AwsLcVerifier<A> {
    fn accept_revocation(&self, envelope: &[u8], artifact: &[u8]) -> Result<(), TrustDeny> {
        let parsed = parse_envelope(envelope)?;
        if parsed.kind() != TrustKind::Revocation {
            return Err(TrustDeny::BadKind);
        }
        if !same(parsed.digest(), &sha384(artifact)) {
            return Err(TrustDeny::DigestMismatch);
        }
        if !same(parsed.key_id(), &self.root_id()) {
            return Err(TrustDeny::UnknownKey);
        }
        let ids = parse_revocation_ids(artifact)?;
        if ids.iter().any(|id| same(id, parsed.key_id())) {
            return Err(TrustDeny::Revoked);
        }
        let message = signed_message(&parsed);
        verify_both(
            &self.root_ed,
            &self.root_mldsa,
            &message,
            parsed.ed25519_sig(),
            parsed.mldsa_sig(),
        )?;
        let floor = parse_keyset(&self.keyset_artifact)?.min_revocation_generation;
        let (_recorded, stored) = self.revocation_counter()?;
        if parsed.generation() < floor || parsed.generation() <= stored {
            return Err(TrustDeny::LowGeneration);
        }
        let mut sealed = parsed.to_bytes().to_vec();
        sealed.extend_from_slice(artifact);
        self.commit_revocation(&sealed, parsed.generation())
    }
}

fn seal(generation: u64, artifact: &[u8], signer: &dyn TrustSigner) -> Result<Vec<u8>, TrustDeny> {
    let digest = sha384(artifact);
    let unsigned = ParsedEnvelope::from_parts(
        TrustKind::Revocation,
        signer.signer_key_id(),
        generation,
        digest,
        &[0u8; ED_SIG],
        &[0u8; MLDSA_SIG],
    )?;
    let message = signed_message(&unsigned);
    let (ed_sig, mldsa_sig) = signer.sign(&message)?;
    let parsed = ParsedEnvelope::from_parts(
        TrustKind::Revocation,
        signer.signer_key_id(),
        generation,
        digest,
        &ed_sig,
        &mldsa_sig,
    )?;
    let mut out = parsed.to_bytes().to_vec();
    out.extend_from_slice(artifact);
    Ok(out)
}

fn ids_bytes(ids: &[[u8; KEY_ID_LEN]]) -> Vec<u8> {
    let mut artifact = Vec::with_capacity(ids.len() * KEY_ID_LEN);
    for id in ids {
        artifact.extend_from_slice(id);
    }
    artifact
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

fn hex_id(id: &[u8; KEY_ID_LEN]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(KEY_ID_LEN * 2);
    for byte in id {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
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

fn open_flags() -> Option<i32> {
    #[cfg(all(
        unix,
        any(
            all(
                any(target_os = "linux", target_os = "android"),
                any(
                    target_arch = "x86_64",
                    target_arch = "x86",
                    target_arch = "aarch64",
                    target_arch = "arm",
                    target_arch = "powerpc",
                    target_arch = "powerpc64"
                )
            ),
            target_os = "macos"
        )
    ))]
    {
        Some(O_NOFOLLOW | O_NONBLOCK)
    }
    #[cfg(not(all(
        unix,
        any(
            all(
                any(target_os = "linux", target_os = "android"),
                any(
                    target_arch = "x86_64",
                    target_arch = "x86",
                    target_arch = "aarch64",
                    target_arch = "arm",
                    target_arch = "powerpc",
                    target_arch = "powerpc64"
                )
            ),
            target_os = "macos"
        )
    )))]
    {
        None
    }
}

fn read_checked(path: &Path, bad: TrustDeny) -> Result<Option<Vec<u8>>, TrustDeny> {
    let Some(flags) = open_flags() else {
        return Err(bad);
    };
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(flags);
    }
    let _ = flags;
    let file = match options.open(path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(bad),
        Ok(file) => file,
    };
    let meta = file.metadata().map_err(|_| bad)?;
    if meta.file_type().is_symlink() || !meta.is_file() || !one_link(&meta) {
        return Err(bad);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o777 != 0o600 {
            return Err(bad);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if !owner_matches(&meta) {
            return Err(bad);
        }
    }
    let mut bytes = Vec::new();
    let mut file = file;
    file.read_to_end(&mut bytes).map_err(|_| bad)?;
    Ok(Some(bytes))
}

fn one_link(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() <= 1
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

#[cfg(target_os = "linux")]
fn owner_matches(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(euid) = current_euid() else {
        return false;
    };
    meta.uid() == euid
}

#[cfg(target_os = "linux")]
fn current_euid() -> Option<u32> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let _real = parts.next()?;
        return parts.next()?.parse().ok();
    }
    None
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), TrustDeny> {
    let parent = path.parent().ok_or(TrustDeny::StateWriteFailed)?;
    let name = path
        .file_name()
        .ok_or(TrustDeny::StateWriteFailed)?
        .to_string_lossy();
    fs::create_dir_all(parent).map_err(|_| TrustDeny::StateWriteFailed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(parent)
            .map_err(|_| TrustDeny::StateWriteFailed)?
            .permissions();
        perms.set_mode(0o700);
        fs::set_permissions(parent, perms).map_err(|_| TrustDeny::StateWriteFailed)?;
    }
    let tmp = parent.join(format!(".{name}.tmp"));
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(TrustDeny::StateWriteFailed),
    }
    {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
            if let Some(flags) = open_flags() {
                options.custom_flags(flags);
            }
        }
        let mut file = options
            .open(&tmp)
            .map_err(|_| TrustDeny::StateWriteFailed)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = file
                .metadata()
                .map_err(|_| TrustDeny::StateWriteFailed)?
                .permissions();
            perms.set_mode(0o600);
            file.set_permissions(perms)
                .map_err(|_| TrustDeny::StateWriteFailed)?;
        }
        file.write_all(bytes)
            .map_err(|_| TrustDeny::StateWriteFailed)?;
        file.sync_all().map_err(|_| TrustDeny::StateWriteFailed)?;
    }
    fs::rename(&tmp, path).map_err(|_| TrustDeny::StateWriteFailed)?;
    File::open(parent)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| TrustDeny::StateWriteFailed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{sha384, AwsLcSigner, AwsLcVerifier, TrustPaths};
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair, PqdsaKeyPair, ML_DSA_65_SIGNING};
    use meldi_core::{
        parse_envelope, AuditError, AuditPort, AuditRow, Outcome, ParsedEnvelope, TrustDeny,
        TrustKey, TrustKind, TrustSigner, TrustVerifier, ENVELOPE_LEN, KEY_ID_LEN,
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
        signer: AwsLcSigner,
        leaf: AwsLcSigner,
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
        fixture_floor(0)
    }

    fn fixture_floor(floor: u64) -> Fixture {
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
        let owner = TrustKey {
            ed25519: copy32(root_ed.public_key().as_ref()),
            mldsa65: copy_pub(root_mldsa.public_key().as_ref()),
        };
        let leaf_key = TrustKey {
            ed25519: copy32(leaf_ed.public_key().as_ref()),
            mldsa65: copy_pub(leaf_mldsa.public_key().as_ref()),
        };
        let mut body = Vec::new();
        body.extend_from_slice(&2u16.to_be_bytes());
        body.extend_from_slice(&floor.to_be_bytes());
        for key in [&owner, &leaf_key] {
            body.extend_from_slice(&key.ed25519);
            body.extend_from_slice(&key.mldsa65);
        }
        let signer = AwsLcSigner::from_pairs(root_ed, root_mldsa);
        let leaf = AwsLcSigner::from_pairs(leaf_ed, leaf_mldsa);
        let keyset = seal_kind(TrustKind::Keyset, signer.signer_key_id(), 1, &body, &signer)
            .expect("keyset");
        let artifact = b"plugin-bytes".to_vec();
        let leaf_id = leaf.signer_key_id();
        let plugin = seal_kind(TrustKind::Plugin, leaf_id, 2, &artifact, &leaf).expect("plugin");
        let rows = Rc::new(RefCell::new(Vec::new()));
        let verifier = AwsLcVerifier::new(super::TrustParts::new(
            owner,
            body,
            keyset[..ENVELOPE_LEN].to_vec(),
            TrustPaths {
                revocation: dir.join("revocation"),
                revocation_generation: dir.join("revocation-generation"),
                artifact_generations: dir.join("artifact-gen"),
            },
            "owner-1".to_string(),
            MemAudit {
                rows: Rc::clone(&rows),
            },
        ))
        .expect("verifier");
        Fixture {
            verifier,
            signer,
            leaf,
            rows,
            artifact,
            envelope: plugin[..ENVELOPE_LEN].to_vec(),
            leaf_id,
            dir,
        }
    }

    fn seal_kind(
        kind: TrustKind,
        key_id: [u8; KEY_ID_LEN],
        generation: u64,
        artifact: &[u8],
        signer: &AwsLcSigner,
    ) -> Result<Vec<u8>, TrustDeny> {
        let digest = sha384(artifact);
        let unsigned =
            ParsedEnvelope::from_parts(kind, key_id, generation, digest, &[0u8; 64], &[0u8; 3309])?;
        let message = meldi_core::signed_message(&unsigned);
        let (ed_sig, mldsa_sig) = signer.sign(&message)?;
        let parsed =
            ParsedEnvelope::from_parts(kind, key_id, generation, digest, &ed_sig, &mldsa_sig)?;
        let mut out = parsed.to_bytes().to_vec();
        out.extend_from_slice(artifact);
        Ok(out)
    }

    fn copy32(bytes: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        out.copy_from_slice(bytes);
        out
    }

    fn copy_pub(bytes: &[u8]) -> [u8; super::MLDSA_PUB] {
        let mut out = [0u8; super::MLDSA_PUB];
        out.copy_from_slice(bytes);
        out
    }

    fn assert_one_deny(rows: &Rc<RefCell<Vec<AuditRow>>>, reason: TrustDeny) {
        let rows = rows.borrow();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].outcome(), Outcome::Deny);
        assert_eq!(rows[0].action(), reason.label());
    }

    fn verify_plugin(fix: &mut Fixture) -> Result<(), TrustDeny> {
        fix.verifier
            .verify(TrustKind::Plugin, &fix.envelope, &fix.artifact)
    }

    #[test]
    fn a_real_pair_round_trip_verifies() {
        let mut fix = fixture();
        verify_plugin(&mut fix).expect("verify");
        assert!(fix.rows.borrow().is_empty());
        let gen_dir = fix.dir.join("artifact-gen");
        let file = fs::read_dir(&gen_dir)
            .expect("gen dir")
            .next()
            .expect("gen file")
            .expect("entry");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = file.metadata().expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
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
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("sig");
        assert_eq!(err, TrustDeny::Ed25519);
        assert_one_deny(&fix.rows, TrustDeny::Ed25519);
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
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("mldsa");
        assert_eq!(err, TrustDeny::MlDsa);
        assert_one_deny(&fix.rows, TrustDeny::MlDsa);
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
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("ed");
        assert_eq!(err, TrustDeny::Ed25519);
        assert_one_deny(&fix.rows, TrustDeny::Ed25519);
    }

    #[test]
    fn a_swapped_kind_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[5] = TrustKind::Manifest.as_byte();
        let err = fix
            .verifier
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("kind");
        assert_eq!(err, TrustDeny::BadKind);
        assert_one_deny(&fix.rows, TrustDeny::BadKind);
    }

    #[test]
    fn a_revoked_key_signing_revocation_is_deny() {
        let mut fix = fixture();
        fix.verifier
            .revoke(&fix.signer, &fix.leaf_id)
            .expect("revoke");
        let list = seal_kind(
            TrustKind::Revocation,
            fix.leaf.signer_key_id(),
            2,
            &fix.leaf_id,
            &fix.leaf,
        )
        .expect("list");
        let err = fix
            .verifier
            .verify(TrustKind::Revocation, &list[..ENVELOPE_LEN], &fix.leaf_id)
            .expect_err("verify revocation");
        assert_eq!(err, TrustDeny::BadKind);
        let err = fix
            .verifier
            .ingest_revocation(&list[..ENVELOPE_LEN], &fix.leaf_id)
            .expect_err("ingest");
        assert_eq!(err, TrustDeny::UnknownKey);
    }

    #[test]
    fn a_flipped_digest_bit_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[63] ^= 0x01;
        let err = fix
            .verifier
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("digest");
        assert_eq!(err, TrustDeny::DigestMismatch);
        assert_one_deny(&fix.rows, TrustDeny::DigestMismatch);
    }

    #[test]
    fn an_unknown_key_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope[6] ^= 0x01;
        let err = fix
            .verifier
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("key");
        assert_eq!(err, TrustDeny::UnknownKey);
        assert_one_deny(&fix.rows, TrustDeny::UnknownKey);
    }

    #[test]
    fn a_revoked_key_is_deny() {
        let mut fix = fixture();
        fix.verifier
            .revoke(&fix.signer, &fix.leaf_id)
            .expect("revoke");
        assert_eq!(fix.rows.borrow().len(), 1);
        assert_eq!(fix.rows.borrow()[0].outcome(), Outcome::Allow);
        assert_eq!(fix.rows.borrow()[0].action(), "trust-revoke");
        fix.rows.borrow_mut().clear();
        let err = verify_plugin(&mut fix).expect_err("revoked");
        assert_eq!(err, TrustDeny::Revoked);
        assert_one_deny(&fix.rows, TrustDeny::Revoked);
    }

    #[test]
    fn a_lower_generation_is_deny() {
        let mut fix = fixture();
        verify_plugin(&mut fix).expect("first");
        let gen_dir = fix.dir.join("artifact-gen");
        let path = fs::read_dir(&gen_dir)
            .expect("dir")
            .next()
            .expect("file")
            .expect("entry")
            .path();
        super::write_private_atomic(&path, &5u64.to_be_bytes()).expect("gen");
        fix.rows.borrow_mut().clear();
        let err = verify_plugin(&mut fix).expect_err("gen");
        assert_eq!(err, TrustDeny::LowGeneration);
        assert_one_deny(&fix.rows, TrustDeny::LowGeneration);
    }

    #[test]
    fn one_key_generation_does_not_block_another() {
        let mut fix = fixture();
        let root_artifact = b"root-plugin".to_vec();
        let root_env = seal_kind(
            TrustKind::Plugin,
            fix.signer.signer_key_id(),
            5,
            &root_artifact,
            &fix.signer,
        )
        .expect("root plugin");
        fix.verifier
            .verify(TrustKind::Plugin, &root_env[..ENVELOPE_LEN], &root_artifact)
            .expect("root");
        verify_plugin(&mut fix).expect("leaf still valid");
        fix.verifier
            .revoke(&fix.signer, &fix.signer.signer_key_id())
            .expect_err("cannot revoke the signer");
        verify_plugin(&mut fix).expect("leaf after other key");
    }

    #[test]
    fn a_missing_revocation_file_after_revoke_is_deny() {
        let mut fix = fixture();
        fix.verifier
            .revoke(&fix.signer, &fix.leaf_id)
            .expect("revoke");
        fs::remove_file(fix.dir.join("revocation")).expect("remove");
        fix.rows.borrow_mut().clear();
        let err = verify_plugin(&mut fix).expect_err("missing");
        assert_eq!(err, TrustDeny::RevocationUnreadable);
        assert_one_deny(&fix.rows, TrustDeny::RevocationUnreadable);
    }

    #[test]
    fn a_lower_revocation_generation_is_deny() {
        let mut fix = fixture();
        fix.verifier
            .revoke(&fix.signer, &fix.leaf_id)
            .expect("revoke");
        super::write_private_atomic(&fix.dir.join("revocation-generation"), &5u64.to_be_bytes())
            .expect("counter");
        fix.rows.borrow_mut().clear();
        let err = verify_plugin(&mut fix).expect_err("low");
        assert_eq!(err, TrustDeny::LowGeneration);
        assert_one_deny(&fix.rows, TrustDeny::LowGeneration);
    }

    #[test]
    fn a_non_owner_revocation_signer_is_deny() {
        let mut fix = fixture();
        let list = seal_kind(
            TrustKind::Revocation,
            fix.leaf.signer_key_id(),
            1,
            &fix.leaf_id,
            &fix.leaf,
        )
        .expect("list");
        let err = fix
            .verifier
            .ingest_revocation(&list[..ENVELOPE_LEN], &fix.leaf_id)
            .expect_err("signer");
        assert_eq!(err, TrustDeny::UnknownKey);
        assert_one_deny(&fix.rows, TrustDeny::UnknownKey);
    }

    #[test]
    fn a_revoked_signer_on_the_revocation_list_is_deny() {
        let mut fix = fixture();
        let root_id = fix.signer.signer_key_id();
        let list =
            seal_kind(TrustKind::Revocation, root_id, 1, &root_id, &fix.signer).expect("list");
        let err = fix
            .verifier
            .ingest_revocation(&list[..ENVELOPE_LEN], &root_id)
            .expect_err("self");
        assert_eq!(err, TrustDeny::Revoked);
        assert_one_deny(&fix.rows, TrustDeny::Revoked);
    }

    #[test]
    fn a_bad_generation_file_is_state_unreadable() {
        let mut fix = fixture();
        let path = fix.dir.join("artifact-gen");
        fs::create_dir_all(&path).expect("dir");
        let file = path.join("bad");
        fs::write(&file, 5u64.to_be_bytes()).expect("write");
        let parsed = parse_envelope(&fix.envelope).expect("parse");
        let target = fix
            .verifier
            .artifact_gen_path(parsed.key_id(), parsed.kind());
        fs::rename(&file, &target).expect("rename");
        let err = verify_plugin(&mut fix).expect_err("mode");
        assert_eq!(err, TrustDeny::StateUnreadable);
        assert_one_deny(&fix.rows, TrustDeny::StateUnreadable);
    }

    #[test]
    fn a_trailing_byte_is_deny() {
        let mut fix = fixture();
        let mut envelope = fix.envelope.clone();
        envelope.push(0);
        let err = fix
            .verifier
            .verify(TrustKind::Plugin, &envelope, &fix.artifact)
            .expect_err("trail");
        assert_eq!(err, TrustDeny::BadEnvelope);
        assert_one_deny(&fix.rows, TrustDeny::BadEnvelope);
    }

    #[test]
    fn a_short_signature_is_deny() {
        let mut fix = fixture();
        let envelope = &fix.envelope[..ENVELOPE_LEN - 1];
        let err = fix
            .verifier
            .verify(TrustKind::Plugin, envelope, &fix.artifact)
            .expect_err("short");
        assert_eq!(err, TrustDeny::BadEnvelope);
        assert_one_deny(&fix.rows, TrustDeny::BadEnvelope);
    }

    #[test]
    fn an_unreadable_revocation_file_is_deny() {
        let mut fix = fixture();
        fs::create_dir(fix.dir.join("revocation")).expect("dir");
        let err = verify_plugin(&mut fix).expect_err("list");
        assert_eq!(err, TrustDeny::RevocationUnreadable);
        assert_one_deny(&fix.rows, TrustDeny::RevocationUnreadable);
    }

    #[test]
    fn a_signed_floor_blocks_a_deleted_revocation_state() {
        let mut fix = fixture_floor(3);
        let err = verify_plugin(&mut fix).expect_err("floor");
        assert_eq!(err, TrustDeny::RevocationUnreadable);
        assert_one_deny(&fix.rows, TrustDeny::RevocationUnreadable);
    }

    #[test]
    fn a_list_below_the_floor_is_rejected_without_a_counter() {
        let mut fix = fixture_floor(5);
        let artifact = fix.leaf_id.to_vec();
        let sealed = seal_kind(
            TrustKind::Revocation,
            fix.signer.signer_key_id(),
            1,
            &artifact,
            &fix.signer,
        )
        .expect("list");
        super::write_private_atomic(&fix.dir.join("revocation"), &sealed).expect("write");
        fix.rows.borrow_mut().clear();
        let err = verify_plugin(&mut fix).expect_err("below");
        assert_eq!(err, TrustDeny::LowGeneration);
        let err = fix
            .verifier
            .ingest_revocation(&sealed[..ENVELOPE_LEN], &artifact)
            .expect_err("ingest");
        assert_eq!(err, TrustDeny::LowGeneration);
    }

    #[test]
    fn only_the_root_may_sign_a_keyset() {
        let mut fix = fixture();
        let sealed = seal_kind(
            TrustKind::Keyset,
            fix.leaf.signer_key_id(),
            1,
            b"leaf-keyset",
            &fix.leaf,
        )
        .expect("seal");
        let err = fix
            .verifier
            .verify(TrustKind::Keyset, &sealed[..ENVELOPE_LEN], b"leaf-keyset")
            .expect_err("leaf keyset");
        assert_eq!(err, TrustDeny::UnknownKey);
        assert_one_deny(&fix.rows, TrustDeny::UnknownKey);
    }

    #[test]
    fn sha384_is_the_only_digest_width() {
        assert_eq!(sha384(b"artifact").len(), 48);
        let mut raw = vec![0u8; ENVELOPE_LEN];
        raw[0..4].copy_from_slice(b"MLTR");
        raw[4] = 1;
        raw[5] = 1;
        raw[62] = 1;
        let parsed = parse_envelope(&raw).expect("shape");
        assert_eq!(parsed.to_bytes().len(), ENVELOPE_LEN);
    }
}
