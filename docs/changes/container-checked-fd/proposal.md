# Proposal: Container binding fails closed

## Why

`/proc/self/fd/N` and `/dev/fd/N` name an fd in this process. The Docker daemon, a macOS VM, and a spawned Podman do not see that fd. No checked-fd handoff exists yet. A mount string is not that handoff.

## What changes

Container binding fails closed on every platform. The core returns `NoHandoff`. It emits no mount. Runtime argv construction moves to the container adapter, and that function also returns `NoHandoff`. `PathHoldPlan` is not `Clone`. It stores no fd number. P3-1 / PR3-3 stays open until a spike proves the mount.

## Capabilities

- Modified: `sandbox-port`: the container tier returns `NoHandoff` and emits no mount.
- New: none. The living spec stays empty until a change is archived.

## Appetite

One product slice. Tests land with the fail-closed bind.

## No-gos

- No endpoint and no listener.
- No runtime spawn. This slice does not claim a live container run.
- No crypto.
- No new dependency. `libc` stays out.
- No handoff. This slice does not build one.
- No seccomp stand-in and no loopback-block claim.
- No `openat2` and no `RESOLVE_BENEATH`.
- No owner-only approval path.
- No change to `apply_write`.
- No edit to spike S3.

## Impact

Sandbox grants. The crate still opens one host file, then refuses the container mount. It stores no secret value. Dev Security reviews this sandbox change.
