# Design: Built-in trust verifier

- Status: Draft. This file is the change design. ADR-0021 is the decision.
- Date: 2026-12-11.
- Related: R-SAFE-15, R-SAFE-16, R-SAFE-17. ADR-0015. ADR-0021. P3-7.

## 4. Proposed design

### 4.2 Components and responsibilities

`TrustVerifier` lives in `meldi-core`. The parser lives there too. `AwsLcVerifier` in `meldi-local` calls aws-lc-rs 1.19.0. The calls are `signature::ED25519` and `signature::ML_DSA_65`. The core has no crypto crate.

### 4.3 Interfaces and contracts

The envelope is 3484 bytes. It is big-endian. A short buffer or a trailing byte fails closed. The digest algorithm byte is 1. That means SHA-384. The envelope cannot pick another hash.

The check order is: exact length, known version and kind, expected kind, key id in the pinned keyset, revocation generation, key id not revoked, artifact generation for that key id and kind, SHA-384 compare, Ed25519, then ML-DSA-65. Both signatures must pass. `verify` does not accept a revocation list.

The keyset body is a count, a minimum revocation generation, and raw public keys. An empty set is rejected. A repeated key is rejected. The project root key signs that body. Only the root key may sign kind Keyset. The root key must be in the set. Deleting both revocation files does not restore an empty set when that minimum is above zero. A higher-generation list may omit a key. That omission un-revokes the key. The revocation body is strictly sorted unique key ids. Only the root key may sign that body. A revoked key may not sign it.

Artifact generation is one 0600 file per key id and kind. The revocation generation counter is a different 0600 file. A higher generation for one key does not deny another key. The files are read on every call. A read uses `O_NOFOLLOW` and then fstat. The checks are owner, regular file, and mode 0600.

The list file is written first. The revocation generation counter is written second. The counter is the commit. A reader accepts the list when the generations are equal. A lower list generation is denied. A higher list generation is not live. A missing list after the counter exists is denied. A bad read is `StateUnreadable`. A bad write is `StateWriteFailed`. A low generation value stays `LowGeneration`.

The scope-name rule for P3-8 and P3-9 is `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. This slice does not check names.

### 4.5 Error handling

Each deny writes one audit row. The label is a fixed reason such as `trust-deny-bad-kind`. It holds no raw bytes. A revoke writes the set, then one `trust-revoke` row. That row is Allow. An unreadable revocation list is deny.

### 4.6 Security and privacy

Hashes are SHA-384 only. Signing is hybrid Ed25519 and ML-DSA-65. This slice does not use SHA-256. It does not write a private key to a file.

## 6. Testing and acceptance

Each EARS line in `specs/trust-verifier/spec.md` names a test in `app/meldi-local` or `app/meldi-core`.
