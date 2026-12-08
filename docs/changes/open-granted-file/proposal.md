# Proposal: Open one granted host file

## Why

The granted-path hold checks a path as text. It does not resolve a symbolic link. It does not open the host file. The read approval sits on the value the caller passes. A trailing slash is the only directory check.

## What changes

The core stores the read approval. `apply_read` takes a grant id. The core canonicalizes the approved host file. It opens that regular file read-only. Then it calls `SandboxPort` for a read-only hold. A symlink that leaves the grant, a canonical path that is not the granted file, a missing file, and a directory leave the port uncalled. A hold that is not read-only still leaves the port uncalled. The container argv does not gain a seccomp profile. The host base profile is absent.

## Capabilities

- Modified: `sandbox-port`: the core approval record, the canonicalize check, and one read-only open.
- New: none. The living spec stays empty until a change is archived.

## Appetite

One product slice. Tests land with the open.

## No-gos

- No listener and no published port.
- No runtime spawn. Podman, Docker, and the Wasmtime CLI stay out of this crate.
- No writable mount.
- No claim that the Wasmtime CLI enforces a write denial.
- No crypto. This slice has no TLS, no signature, no hash, and no cipher.
- No seccomp stand-in. The host base profile is absent. The argv does not claim a loopback block.
- No edit to spike S3.

## Impact

Sandbox grants. The crate reads one host file. It stores no secret value. Dev Security reviews this sandbox change.
