# Design: Built-in trust verifier

- Status: Draft. This file is the change design. ADR-0021 is the decision.
- Date: 2026-12-11.
- Related: R-SAFE-15, R-SAFE-16, R-SAFE-17. ADR-0015. ADR-0021. P3-7.

## 4. Proposed design

### 4.2 Components and responsibilities

`TrustVerifier` lives in `meldi-core`. The parser lives there too. `AwsLcVerifier` in `meldi-local` calls aws-lc-rs 1.19.0. The calls are `signature::ED25519` and `signature::ML_DSA_65`. The core has no crypto crate.

### 4.3 Interfaces and contracts

The envelope is 3484 bytes. It is big-endian. A short buffer or a trailing byte fails closed. The digest algorithm byte is 1. That means SHA-384. The envelope cannot pick another hash.

The check order is: exact length, known version and kind, key id in the pinned keyset, key id not revoked, SHA-384 compare, Ed25519, then ML-DSA-65. Both signatures must pass.

The keyset body is a count and raw public keys. The project root key signs that body. The revocation body is the sorted key ids. The highest generation is a 0600 file. A lower generation is denied. The files are read on every call.

The scope-name rule for P3-8 and P3-9 is `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. This slice does not check names.

### 4.5 Error handling

Each deny writes one audit row. The row label is `trust-deny`. A revoke writes the set, then one `trust-revoke` row. An unreadable revocation list is deny.

### 4.6 Security and privacy

Hashes are SHA-384 only. Signing is hybrid Ed25519 and ML-DSA-65. This slice does not use SHA-256. It does not write a private key to a file.

## 6. Testing and acceptance

Each EARS line in `specs/trust-verifier/spec.md` names a test in `app/meldi-local` or `app/meldi-core`.
