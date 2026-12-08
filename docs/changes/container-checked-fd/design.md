# Design: Container binding fails closed

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-08.
- Related: ADR-0008, ADR-0013, R-SAFE-6, R-SAFE-7. Prior delta: `docs/changes/open-granted-file/`.
- Cite `specs/sandbox-port/spec.md:109`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  OPEN["Open the granted file"] --> BIND{"Checked-fd handoff"}
  BIND -->|None exists| STOP["NoHandoff. No mount. Port stays uncalled"]
```

### 4.2 Components and responsibilities

`meldi-core` opens the granted file. `bind_checked_fd` then returns `NoHandoff`. The core does not call `SandboxPort`. The container adapter owns runtime argv construction. `container_runtime_argv` returns `NoHandoff`. It does not emit a mount.

The inode seam is test-only. A production build does not compile it.

### 4.3 Interfaces and contracts

`/proc/self/fd/N` and `/dev/fd/N` name an fd in the process that opens that path. That process is Meldilorn. The Docker daemon is a different process. It resolves its own fd table (https://docs.docker.com/engine/storage/bind-mounts/). A macOS Docker VM cannot see the host `/dev/fd` table (https://docs.docker.com/desktop/setup/install/mac-install/). The Rust standard library owns the fd in `OwnedFd`, which is not `Clone`, and the open sets close-on-exec (https://doc.rust-lang.org/std/os/fd/struct.OwnedFd.html). A spawned Podman does not inherit that fd (`O_CLOEXEC`, https://man7.org/linux/man-pages/man2/open.2.html). No handoff across that boundary exists. This slice does not build one.

macOS fails closed in its own branch. Linux fails closed in its own branch. Every other platform fails closed too.

`PathHoldPlan` does not implement `Clone`. The plan stores no fd number. A clone cannot outlive the fd, because a clone of the plan does not compile. The open `File` is the fd owner. It is not `Clone`.

The requirement text to cite is `specs/sandbox-port/spec.md:109`.

P3-1 / PR3-3 stays open until a spike proves the mount.

### 4.4 Data and state

`OpenedGrant` still names the plan and the file. This slice does not return it for a container read. The core returns `NoHandoff` first.

### 4.5 Error handling

`HoldError::NoHandoff` is the typed error. The text has no host path and no fd number. The port stays uncalled. `CoreError::Adapter` still stores no adapter string.

### 4.6 Security and privacy

This slice emits no mount, no endpoint, and no listener. It does not spawn a runtime. It does not claim a live container run. Seccomp, the loopback block, `openat2` / `RESOLVE_BENEATH`, the owner-only approval path, and `apply_write` stay carries.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. Clients offer `X25519MLKEM768` first. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305. Hashes stay SHA-384, SHA-512, or SHA-3.

## 5. Alternatives considered

### Emit `/proc/self/fd/N` as the volume source

Plain summary: put this process's fd path in the mount argument.

- Pros: the string names the open file in this process.
- Cons: the daemon, the macOS VM, and a spawned Podman do not see that fd.
- Why not: that mount is not a handoff. Binding fails closed instead.

### Build the handoff in this slice

Plain summary: pass the fd into the runtime with a proven channel.

- Pros: a later container could use the checked file.
- Cons: no such channel is proven here.
- Why not: this slice does not build the handoff.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| Linux binding fails closed | `container_bind_fails_closed_on_linux` |
| macOS binding fails closed | `container_bind_fails_closed_on_macos` |
| A dropped file leaves no fd number | `stale_or_cloned_plan_has_no_fd_number` |
| The core builds no container argv | `core_does_not_build_container_runtime_argv` |

The requirement SHALL is `specs/sandbox-port/spec.md:109`.

## 7. Rollout

This slice stays in `meldi-core`. The shell and the page do not call it yet. Archive this delta into `docs/specs/sandbox-port/spec.md` after merge.

## 8. Risks

P3-1 / PR3-3 stays open until a spike proves the mount. Seccomp, the loopback block, `openat2` / `RESOLVE_BENEATH`, the owner-only approval path, and `apply_write` stay open. A live container run stays open. `O_NONBLOCK` stays set on the returned fd.

## 9. Architecture lesson

An fd path is resolved by the process that opens it. A mount string in this process is not a handoff to the runtime. Until that handoff is proven, the core emits no mount.
