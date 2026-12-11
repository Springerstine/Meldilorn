# Proposal: Built-in trust verifier

## Why

A plug-in load needs an offline check. ADR-0015 requires Ed25519 and ML-DSA-65. Both must pass. The envelope was open. Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision.

## What changes

The core parses a fixed binary envelope. `meldi-local` verifies it with aws-lc-rs 1.19.0. A bad check is Deny and one audit row. The owner can revoke a key at once.

## Capabilities

- New: `trust-verifier`: R-SAFE-15, R-SAFE-16, R-SAFE-17.

## Appetite

One product slice. Tests mint keys in memory. No key file is committed.

## No-gos

- No P3-8 code.
- No P3-9 code.
- No virtualization.
- No at-rest encryption.
- No container mount.
- No listener.
- No SHA-256.
- No new external crate.

## Impact

One port in `meldi-core` and one adapter in `meldi-local`. Dev Security reviews the signatures.
