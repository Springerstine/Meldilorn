# Checked-fd handoff options

- Status: DECIDED. This file lists the options. The decision is ADR-0019. This file is not the ADR.
- Date: 2026-12-10.
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Related: ADR-0008, ADR-0019 (`../decisions/0019-private-staging-copy.md`), P3-1c and P3-14 in `phase3-build-plan.md`, `../changes/container-checked-fd/design.md`.

Zachary approved the long-term recommendation; that recommendation is A + D (Dec 10, 2026, 2:24 PM CT). ADR-0019 records that approval. This note does not build the slice. P3-1 / PR3-3 stays open until that slice proves the mount.

## 1. Why binding fails closed

The core opens the granted file in this process. This process resolves an fd path. `/proc/self/fd/N` and `/dev/fd/N` name an fd in the process that opens that path. That process is Meldilorn. `/proc/self/fd/N` and `/dev/fd/N` are not a handoff.

The Docker daemon is a different process. A file descriptor is an index in that process's table of open file descriptors (https://man7.org/linux/man-pages/man2/open.2.html). Bind mounts are created on the Docker daemon host. On Docker Desktop, that host is a Linux VM (https://docs.docker.com/engine/storage/bind-mounts/).

The standard library sets `CLOEXEC` by default on every fd it opens (https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#method.exec). A spawned Podman does not inherit that fd.

The core returns `NoHandoff`. It emits no mount. Runtime argv stays in the adapter. That function also returns `NoHandoff`. The merged slice does not spawn Podman or Docker.

## 2. What this note does not add

This note adds no crypto. It adds no endpoint. It adds no listener.

A later build that adds crypto we control uses this rule. TLS is 1.3 only. Key exchange is `X25519MLKEM768`. Clients offer `X25519MLKEM768` first. There is no silent classical fallback. Signing is hybrid Ed25519 plus ML-DSA-65. Symmetric crypto is AES-256-GCM or ChaCha20-Poly1305. This note does not implement any of that. `X25519MLKEM768` cannot sign (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024).

## 3. Options

Four options follow. ADR-0019 accepts Option A with Option D. None of these options closes P3-1 / PR3-3.

### A. Staging copy

**What it is.** The core reads the open file in this process. The core writes those bytes to a new file. The container mounts that new file by a normal path.

**Pros.**

- The runtime opens a normal file. The Docker daemon uses its own fd table for that new path.
- A macOS VM can mount a file the VM can see. This option does not use `/dev/fd`.
- The copy can use safe Rust. `meldi-core` has `forbid(unsafe_code)`.

**Cons.**

- The new file is a second object. It is not the open fd.
- The copy takes disk space and time.
- The staging path is a new file. The core must create it, limit it, and delete it.
- A later write to the source does not change the staged file.
- The checked identity stays on the source fd. The checks are dev, inode, `nlink`, and the symlink loop (`../changes/container-checked-fd/specs/sandbox-port/spec.md` line 82). The staging file needs its own protection.

**Architecture lesson.** A copy is a new file. The process that opens the copy resolves that new path. The original fd stays in this process.

### B. Stream

**What it is.** This process reads the open fd. It sends those bytes to the container as a stream. The container receives bytes. It does not receive a host fd path.

**Pros.**

- The bytes come from the fd this process already holds.
- The Docker daemon does not resolve `/proc/self/fd/N` or `/dev/fd/N`.
- A macOS VM does not need `/dev/fd`.
- A byte copy can use safe Rust.

**Cons.**

- A stream is not a file mount. A module that needs a path, a seek, or a file size can fail.
- This process must stay up while it copies the bytes.
- A large file takes time. It can also take memory.
- A stream does not prove a mount.
- The checked identity stays on the source fd. The checks are dev, inode, `nlink`, and the symlink loop (`../changes/container-checked-fd/specs/sandbox-port/spec.md` line 82). The stream needs its own protection.

**Architecture lesson.** A stream moves bytes across a process boundary. It does not move an fd number into another fd table.

### C. Podman preserve-fds (needs unsafe)

**What it is.** Podman can pass extra fds to the container process. The flag is `--preserve-fds=N`. The total fd count is 3+N (https://docs.podman.io/en/latest/markdown/podman-run.1.html). This option needs `unsafe`. The standard library sets `O_CLOEXEC` on the open. A safe spawn does not hand that fd to the child. Clearing close-on-exec, or running code in `pre_exec`, needs `unsafe` (https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#method.pre_exec). `meldi-core` has `forbid(unsafe_code)`.

**Pros.**

- On a local Linux Podman client, the child can inherit the open fd.
- This option writes no second file.

**Cons.**

- The option needs `unsafe`. The crate forbids `unsafe` today.
- Podman says `--preserve-fds` is not available with the remote Podman client. That includes Mac and Windows, except WSL2 (https://docs.podman.io/en/latest/markdown/podman-run.1.html).
- The Docker daemon has its own fd table. A file descriptor is an index in that process's table of open file descriptors (https://man7.org/linux/man-pages/man2/open.2.html). This flag does not change that daemon.
- Bind mounts are created on the Docker daemon host. On Docker Desktop, that host is a Linux VM (https://docs.docker.com/engine/storage/bind-mounts/). Remote Podman on macOS is outside this flag.
- `/proc/self/fd/N` and `/dev/fd/N` in this process are still not a handoff.

**Architecture lesson.** Fd inheritance is a contract with the local client that starts the runtime. A daemon fd table and a VM sit outside that contract.

### D. Keep fail-closed

**What it is.** Keep the merged behavior. Binding fails closed on every platform. The core returns `NoHandoff`. It emits no mount. The core does not use `/proc/self/fd/N` or `/dev/fd/N` as a mount source.

**Pros.**

- The behavior matches the merged design.
- The core adds no mount, no copy, no stream, no listener, and no `unsafe`.
- Linux, macOS, and every other platform return `NoHandoff`.

**Cons.**

- The container tier still has no proven mount of the granted file.
- The container half of R-SAFE-6 stays unmet until a spike proves a mount.
- A product that needs that mount waits for a later decision.

**Architecture lesson.** An fd path is resolved by the process that opens it. A mount string in this process is not a handoff to the runtime. Until a handoff is proven, the core emits no mount.

## 4. Decision

Status: DECIDED. The decision equals A + D. Zachary approved the long-term recommendation; that recommendation is A + D (Dec 10, 2026, 2:24 PM CT). The ADR is `../decisions/0019-private-staging-copy.md`. This note does not build the slice. P3-1 / PR3-3 stays open until that slice proves the mount.
