# Proposal: Granted-path hold

## Why

ADR-0008 is accepted. Spike S3 recorded one split. A container holds a granted path read-only. The Wasmtime CLI `--dir` preopen does not. The product core still has no grant check.

## What changes

`app/meldi-core` checks a read grant before `SandboxPort`. A container plan mounts the granted path read-only. A Wasmtime CLI plan records `PathHold::NotReadOnly`. The crate does not spawn a runtime.

## Capabilities

- New: `sandbox-port`: the core grant check and the granted-path hold.
- Modified: none in `docs/specs/`. The living spec waits until this change is archived.

## Appetite

One product slice. Tests land with the grant check.

## No-gos

- No listener and no published port.
- No network flag on the plan.
- No runtime spawn. Podman, Docker, and the Wasmtime CLI stay out of this crate.
- No writable mount.
- No claim that the Wasmtime CLI enforces a write denial.
- No crypto. This slice has no TLS, no signature, no hash, and no cipher.
- No edit to spike S3.
- No edit to the open docs pull request.

## Impact

Sandbox grants. Dev Security reviews this change. The crate stores no secret value.
