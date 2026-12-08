# Design: Container checked fd

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-08.
- Related: ADR-0008, ADR-0013, R-SAFE-6, R-SAFE-7. Prior delta: `docs/changes/open-granted-file/`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  OPEN["Open the granted file"] --> FD["Checked fd"]
  FD --> SAME["Re-check in this call"]
  SAME -->|Mismatch| STOP["SandboxPort stays uncalled"]
  SAME -->|Match| VOL["Volume source is the checked fd"]
  VOL --> ADAPT["Container adapter"]
```

### 4.2 Components and responsibilities

`meldi-core` opens the granted file. Then `bind_checked_fd` builds the volume from that fd. `ContainerAdapter` re-checks the fd path in `apply_granted_path`. The adapter does not spawn Podman or Docker.

The inode seam is test-only. A production build does not compile it.

### 4.3 Interfaces and contracts

The volume argument is `{checked-fd}:{guest}:ro`. On Linux the checked fd path is `/proc/self/fd/N`. On macOS it is `/dev/fd/N`. The bare host path is not that argument. `host_file` on the plan stays the approved path. The adapter stats it. The adapter does not mount it.

`bind_checked_fd` stats the open file, the fd path, and the approved path. Those three must share one device and one inode. Then the function builds the volume argument.

The parent-symlink branch compares the canonicalize result. It does not drop that result. A mismatch returns `CanonicalPathOutside`.

A case-only mismatch on a case-insensitive file system fails closed. The compare uses the path text. A different case is not the walked path.

A symlink loop makes `canonicalize` fail. This crate does not map ELOOP to its own error. The I/O map returns `HostFileUnreadable`.

`/a/bc` does not match grant root `/a/b`. The root does not match as a granted file. `canonical_matches` returns false for both.

`CoreError::Adapter` does not store the adapter string. That string can hold a host path. The core drops it.

`FileRule`, `Manifest`, `PathHoldPlan`, and `OpenedGrant` do not implement `Debug`. Those values hold host paths. Code does not format them with `Debug`.

The test-seam `cfg` is `all(test, unix)` on the seam and on the call site.

### 4.4 Data and state

`OpenedGrant` still holds the plan and the open file. The file stays open while the adapter runs. The fd number in `/proc/self/fd/N` is that open file.

### 4.5 Error handling

A fd mismatch returns `HoldError::CheckedFd`. The text does not include a host path. The port stays uncalled. An adapter error returns `CoreError::Adapter`. The display text is fixed. It does not include the adapter string.

A parent symlink whose canonicalize result differs returns `CanonicalPathOutside`. A symlink loop returns `HostFileUnreadable`. This crate does not map ELOOP to its own error.

### 4.6 Security and privacy

The mount source is the checked fd. The same call re-checks it. The container argv keeps `--network=none`, `--user 65534:65534`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit=32`, and `--memory=128m`.

This slice does not set `seccomp=`. It does not claim a loopback block. It does not call `openat2`. It does not add an owner-only approval path. `apply_write` still takes `Approval`.

This slice adds no endpoint and no listener. It does not spawn a runtime. It does not claim a live container run.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. Clients offer `X25519MLKEM768` first. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305. Hashes stay SHA-384, SHA-512, or SHA-3.

## 5. Alternatives considered

### Pass the bare host path and re-check later

Plain summary: keep `{host}:{guest}:ro` and stat the host path in a later call.

- Pros: the argv matches the S3 spike text.
- Cons: the path can change between the check and the later call.
- Why not: the volume source is the checked fd. The re-check is in the bind call.

### Spawn Podman in this slice

Plain summary: run the container and show the mount.

- Pros: a live run would show the fd mount.
- Cons: this slice has no runtime claim. A bad flag can publish a port.
- Why not: a live container run stays open. This slice does not claim one.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| The volume source is the checked fd | `container_volume_uses_checked_fd` |
| An unbound plan has no host path | `unbound_container_plan_omits_the_host_path` |
| `/a/bc`, `/a/b`, and the root do not match | `canonical_prefix_and_root_do_not_match` |
| A case-only mismatch fails closed | `case_only_mismatch_fails_closed` |
| A symlink loop is `HostFileUnreadable` | `parent_symlink_loop_is_unreadable` |
| The adapter string is dropped | `adapter_error_follows_the_check` |
| Path holders are not debug-logged | `sources_do_not_debug_log_path_holders` |

The open-granted-file rows still apply. The inode seam is test-only.

## 7. Rollout

This slice stays in `meldi-core`. The shell and the page do not call it yet. Archive this delta into `docs/specs/sandbox-port/spec.md` after merge.

## 8. Risks

These carries stay open. This slice does not build them. Seccomp stays out. The loopback block stays out. `openat2` / `RESOLVE_BENEATH` stays out. The owner-only approval path stays out. `apply_write` stays as it is. A live container run stays out. `O_NONBLOCK` stays set on the returned fd.

## 9. Architecture lesson

The core opens the file. The volume names that fd. The same call checks the fd again. A bare host path does not become the mount source.
