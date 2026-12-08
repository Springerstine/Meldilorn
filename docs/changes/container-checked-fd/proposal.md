# Proposal: Container checked fd

## Why

The container plan passed the bare host path in the volume argument. A check and a later open can race. The first real container slice must use the checked fd, or re-check the path in the same call.

## What changes

The core opens the granted file. The container volume source is that fd. An example is `/proc/self/fd/N`. The same call re-checks the fd path. The adapter does not receive the bare host path as the volume source. `CoreError::Adapter` does not store the adapter string. `FileRule`, `Manifest`, `PathHoldPlan`, and `OpenedGrant` do not implement `Debug`.

## Capabilities

- Modified: `sandbox-port`: the container volume uses the checked fd.
- New: none. The living spec stays empty until a change is archived.

## Appetite

One product slice. Tests land with the fd bind.

## No-gos

- No endpoint and no listener.
- No runtime spawn. This slice does not claim a live container run.
- No crypto. This slice has no TLS, no signature, no hash, and no cipher.
- No new dependency. `libc` stays out.
- No seccomp stand-in. The argv does not claim a loopback block.
- No `openat2` and no `RESOLVE_BENEATH`.
- No owner-only approval path.
- No change to `apply_write`.
- No edit to spike S3.

## Impact

Sandbox grants. The crate reads one host file. It stores no secret value. Dev Security reviews this sandbox change.
