# ADR-0021: Built-in trust verifier

- Status: ACCEPTED (2026-12-11)
- Date: 2026-12-11
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0009, ADR-0015, ADR-0020. R-SAFE-15, R-SAFE-16, R-SAFE-17. Phase 3 Q12.
- Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision. It covers aws-lc-rs 1.19.0 behind `TrustVerifier`, the v1 envelope, and the ASCII scope-name rule.

## Context and problem

ADR-0015 requires Ed25519 and ML-DSA-65, and both must pass. The envelope design was open. The ML-DSA crate was not named. P3-7 cannot sign until those two items are closed.

## Decision drivers

- Offline verify.
- Both signatures must pass.
- The core stays free of crypto crates.
- Hashes in this slice are SHA-384 only.
- Revoke takes effect at once (phase 3 Q12).

## Options

### Option A: aws-lc-rs 1.19.0 behind `TrustVerifier`

**Plain summary:** `meldi-core` holds the v1 binary envelope and the `TrustVerifier` port. `meldi-local` verifies with aws-lc-rs 1.19.0. The calls are `signature::ED25519` and `signature::ML_DSA_65`.
- Pros: The crate is already in the lock. The published API signs and verifies. The page does not link it.
- Cons: The adapter is host code. A second copy of the public keys lives in the keyset body.

### Option B: A new ML-DSA crate in the core

**Plain summary:** The core calls a new signature crate directly.
- Pros: One call site.
- Cons: The core would gain an external crate. The page build would pull it.

### Option C: Keep the envelope open

**Plain summary:** Do not write signing code.
- Pros: No new format.
- Cons: P3-7 stays blocked. Plug-in load has no verifier.

## Decision outcome

**Option A.**

Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision. It covers aws-lc-rs 1.19.0 behind `TrustVerifier`, the v1 envelope, and the ASCII scope-name rule. The v1 envelope is binary and big-endian. It is 3484 bytes. It is not JSON. The fields are magic `MLTR`, version 1, kind, key id, generation, digest algorithm 1 (SHA-384), digest, Ed25519 signature, and ML-DSA-65 signature.

Kind values are 1 plugin, 2 manifest, 3 keyset, and 4 revocation. The key id is SHA-384 of `meldilorn.keyid.v1`, the Ed25519 public key, and the ML-DSA-65 public key. Both signatures cover the same message. The digest is SHA-384 of the artifact. The envelope cannot select another hash or another signature.

A keyset body is a big-endian count, a minimum revocation generation, and then raw public keys. The project root key signs that body. Only the root key may sign kind Keyset. A revocation body is the sorted key ids. The owner writes that set, then one audit row. Artifact generation is one 0600 file per key id and kind. The revocation generation counter is a separate 0600 file. A lower generation is denied. The check runs on every call. Deleting both revocation files does not restore an empty set when that signed minimum is above zero. A higher-generation revocation list replaces the previous set. The root may omit a key. That omission un-revokes the key. Only the root can sign that list.

The same approval covers the P3-8 and P3-9 scope-name rule. The name is ASCII. The pattern is `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. This slice records the rule. It does not implement it.

## Consequences

- Good: Verify stays offline. One failed signature denies the artifact.
- Good: `meldi-core` stays at zero external dependencies.
- Bad: The keyset body is ours. A later slice must keep this layout.
- P3-8 and P3-9 still do not ship in this slice.

## Architecture lesson

Keep the parser in the core and the signatures in the adapter. Do not let the envelope choose the hash.
