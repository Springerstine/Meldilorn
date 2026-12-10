# ADR-0019: Private staging copy

- Status: ACCEPTED (2026-12-10)
- Date: 2026-12-10
- Decider: Zachary
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0008, `../design/checked-fd-handoff-options.md`, P3-1c, P3-14 in `../design/phase3-build-plan.md`.
- **Zachary approved the long-term recommendation; that recommendation is A + D (Dec 10, 2026, 2:24 PM CT).** His words: "Go with recommendation that benefits us more in the long term".

## Context and problem

Container binding fails closed. This process resolves an fd path. `/proc/self/fd/N` and `/dev/fd/N` are not a handoff. The Docker daemon has its own fd table. A file descriptor is an index in that process's table of open file descriptors (https://man7.org/linux/man-pages/man2/open.2.html). Bind mounts are created on the Docker daemon host. On Docker Desktop, that host is a Linux VM (https://docs.docker.com/engine/storage/bind-mounts/). The standard library sets `CLOEXEC` by default on every fd it opens (https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#method.exec). A spawned Podman does not inherit that fd. P3-1 / PR3-3 stays open until a slice proves the mount.

This ADR records the handoff choice. It does not build the slice.

## Decision drivers

- The mount must work on Linux and on macOS.
- `meldi-core` keeps `forbid(unsafe_code)`.
- A failed check emits no mount.
- The checked identity stays on the source fd.

## Options

### Option A: Private staging copy

The core reads the open source fd. The core writes those bytes to a new file in a private staging directory. The container mounts that new file by a normal path.

- Pros: The runtime opens a normal file. The Docker daemon uses its own fd table for that path. A macOS VM can mount a file the VM can see. The copy uses safe Rust.
- Cons: The new file is a second object. The copy takes disk space and time. The staging path needs its own limit and cleanup. A later write to the source does not change the staged file. The checked identity (dev, inode, `nlink`, and the symlink-loop checks in `../changes/container-checked-fd/specs/sandbox-port/spec.md` line 82) stays on the source fd. The staged file needs its own protection.

### Option B: Stream

This process reads the open fd. It sends those bytes to the container as a stream.

- Pros: The bytes come from the fd this process already holds. The Docker daemon does not resolve `/proc/self/fd/N` or `/dev/fd/N`. A byte copy can use safe Rust.
- Cons: A stream is not a file mount. A module that needs a path, a seek, or a file size can fail. The stream needs its own protection. The checked identity stays on the source fd.

### Option C: Podman `--preserve-fds`

Podman can pass extra fds with `--preserve-fds=N` (https://docs.podman.io/en/latest/markdown/podman-run.1.html). Clearing `CLOEXEC`, or using `pre_exec`, needs `unsafe`.

- Pros: On a local Linux Podman client, the child can inherit the open fd. This option writes no second file.
- Cons: The option needs `unsafe`. `meldi-core` forbids `unsafe`. Podman says `--preserve-fds` is not available with the remote Podman client, including Mac and Windows except WSL2. The Docker daemon has its own fd table. This flag does not change that daemon.

### Option D: Fail closed

A failed check returns no mount. The core emits no mount for that check.

- Pros: The failure path matches the merged fail-closed behavior. The core adds no listener and no `unsafe`.
- Cons: The container tier has no mount until Option A passes every check.

## Decision outcome

**Zachary approved the long-term recommendation; that recommendation is A + D.**

The slice copies from the checked source fd into a private staging directory. The directory permissions allow only the owner. The staged file has its own protection. The slice sets a size limit and fails closed above that limit. This ADR does not pick the byte count. Drop deletes the staged file on a normal return and on unwind. SIGTERM, SIGKILL, abort, and `process::exit` leave the file. The next startup sweep deletes that file. On Linux the staging directory is `$XDG_RUNTIME_DIR/meldilorn/staging` when that runtime directory is set, absolute, and owner-only. Otherwise the directory is `staging` under the owner data directory. A source edit after the copy is not in the staged file. Any failed check emits no mount. The core does not fsync the staged copy.

Before P3-14 creates a staged file, the slice does two more things. The staging directory mode is `0o700`. The staged file mode is `0o600`. At startup the core sweeps stale staged files. A file left by a crash is deleted. This ADR does not build that sweep. P3-14 is still the build slice.

Option C is deferred. It may return later as a Linux-only add-on outside `meldi-core`. `meldi-core` keeps `forbid(unsafe_code)`.

This ADR does not build the slice. P3-1 / PR3-3 stays open until that slice proves the mount.

## Consequences

- Good: One path can run on Linux and on macOS without `unsafe`.
- Good: A failed check still emits no mount.
- Bad: The staged file is a second object. The slice must limit it, protect it, and delete it.
- Bad: Option C stays out of `meldi-core`.

This ADR adds no crypto. It adds no endpoint. It adds no listener. A later slice that adds crypto we control uses this rule. TLS is 1.3 only. Key exchange is `X25519MLKEM768`. Clients offer `X25519MLKEM768` first. There is no silent classical fallback. Signing is hybrid Ed25519 plus ML-DSA-65. Symmetric crypto is AES-256-GCM or ChaCha20-Poly1305. `X25519MLKEM768` cannot sign (https://www.rfc-editor.org/rfc/rfc10024).

## Architecture lesson

Portable and verifiable first. Per-platform speedups later.
