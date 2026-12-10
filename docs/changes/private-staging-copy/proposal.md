# Proposal: Private staging copy

## Why

Container binding fails closed. ADR-0019 accepts a private staging copy. P3-14 is that slice. The profile store and the memory store are already on main.

## What changes

The core copies bytes from a checked source fd into a private staging directory. The caller passes the size limit. The directory mode is `0o700`. The staged file mode is `0o600`. Drop deletes the staged file on a normal return and on unwind. SIGTERM, SIGKILL, abort, and `process::exit` leave the file. The next startup sweep deletes that file. A failed check emits no mount.

## Capabilities

- New: `private-staging-copy`: copy a checked fd into an owner-only file. ADR-0019 Option A with Option D.

## Appetite

One product slice. Tests land with the copy.

## No-gos

- No proof of a live container mount. P3-1 / PR3-3 stays open.
- No Podman `--preserve-fds`. That option stays outside `meldi-core`.
- No endpoint, no listener, and no crypto.
- No new product byte count. The caller passes the limit.
- No industry logic.

## Impact

One private directory on the owner machine. The container tier still returns `NoHandoff`. This slice adds no endpoint, no listener, and no crypto. Dev Security reviews this change because it adds a file the core writes for a later mount.
