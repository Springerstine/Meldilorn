# Design: Open one granted host file

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-07.
- Related: ADR-0008, ADR-0013, R-SAFE-6, R-SAFE-7. Prior delta: `docs/changes/granted-path-hold/`. Spike result: `docs/changes/spike-s3-sandbox/result.md`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  ID["Grant id"] --> CORE{"Core approval record"}
  CORE -->|Deny, unknown, or wider path| STOP["SandboxPort stays uncalled"]
  CORE -->|Allow| TIER{"Tier hold"}
  TIER -->|NotReadOnly| STOP
  TIER -->|ReadOnly| FILE{"Canonical regular file"}
  FILE -->|Symlink, other path, missing, or directory| STOP
  FILE -->|The granted file| OPEN["Open read-only"]
  OPEN --> PORT["SandboxPort"]
```

### 4.2 Components and responsibilities

`meldi-core` keeps the grant check. The core stores each read approval. `record_read` is `pub(crate)`. Only this crate can store an Allow record. `apply_read` takes the grant id, the host path, and the tier. The caller does not pass the approval into `apply_read`.

`apply_write` still takes `Approval`. This slice has no writable mount. That call still leaves the port uncalled.

`SandboxPort` stays crate-private. The core calls it after the file check and only for `PathHold::ReadOnly`.

### 4.3 Interfaces and contracts

The stored host file is the only approved mount source. `host_path` must equal that path. The check is lexical first. A trailing slash and a `/.` ending stay a directory form.

When the hold is read-only, the core reads the file type. A directory is refused. The core canonicalizes the path. The grant directory is the parent of the approved host file.

A symlink whose target is outside that directory returns `SymlinkLeavesGrant`. A symlink whose target stays in that directory and is not the granted file returns `SymlinkInsideGrant`. A missing file returns `HostFileMissing`. A FIFO, a socket, and a device return `HostNotAFile`. A regular file with `nlink` greater than 1 returns `HostHasHardLink`, because another name can change the same bytes. Each of those leaves the port uncalled.

A regular file whose canonical path is the approved path is opened read-only. On Linux the open sets `O_NOFOLLOW` (`0400000` octal) and `O_NONBLOCK` (`04000` octal) from glibc `bits/fcntl-linux.h`. `O_NONBLOCK` makes a FIFO open return at once. The core then calls `SandboxPort` once.

Supported platforms: Linux full (`O_NOFOLLOW` plus dev and inode). macOS: inode check only, no `O_NOFOLLOW`. Windows: not supported or verified.

A Wasmtime CLI hold still returns `HoldNotReadOnly` before the file check. The port stays uncalled. This slice does not run Wasmtime.

### 4.4 Data and state

The core keeps a map from `GrantId` to the approval, the manifest file path, and the host file. Ids start at 1. An unknown id returns `UnknownGrant`. A full id counter returns `GrantIdsExhausted`. The core does not panic.

The open returns `OpenedGrant`. It holds the plan and the file. The file is open for read. It is not open for write.

### 4.5 Error handling

A deny returns `CoreError::Deny`. A bad path returns `BadPath`. A different host path returns `HostPathNotApproved`. A directory returns `HostIsDirectory`. A missing file returns `HostFileMissing`. A symlink that leaves the grant returns `SymlinkLeavesGrant`. A symlink inside the grant returns `SymlinkInsideGrant`. A non-regular file returns `HostNotAFile`. An extra hard link returns `HostHasHardLink`. A full id counter returns `GrantIdsExhausted`. A canonical path that is not the granted file, and is not one of those symlink results, returns `CanonicalPathOutside`. A Wasmtime CLI hold returns `HoldNotReadOnly`. Each of those paths leaves the port uncalled.

### 4.6 Security and privacy

The approval record lives on the core. `record_read` is crate-private, so an outside caller cannot store Allow. A caller of `apply_read` cannot flip a stored deny.

The file check runs before `SandboxPort`. The container hold stays read-only. The mount is one file.

The container argv keeps `--network=none`, `--user 65534:65534`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit=32`, and `--memory=128m`.

Spike S3 copies `/usr/share/containers/seccomp.json` and denies `socket`, `socketpair`, `bind`, `listen`, `connect`, `accept`, and `accept4`. That deny is the loopback block in the spike. This tree has no copy of that host base profile. A profile whose default action is allow would replace the runtime default. This slice does not write that profile. The argv has no `seccomp=` argument. This slice does not claim a loopback block. Spike S3 recorded that `--network=none` still allowed a loopback bind (`docs/changes/spike-s3-sandbox/result.md`).

This slice does not open a socket and does not spawn a runtime.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65 when the envelope design is no longer open. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305. Hashes stay SHA-384, SHA-512, or SHA-3.

## 5. Alternatives considered

### Trust the caller approval flag

Plain summary: keep `Approval` on the value passed to `apply_read`.

- Pros: the call site stays one struct.
- Cons: the caller can pass allow for a grant the owner denied.
- Why not: the core stores the decision. `apply_read` takes the id.

### Follow a symlink that names the same bytes

Plain summary: open the canonical target when it differs from the approved path.

- Pros: a renamed directory can still open.
- Cons: the target can be a file the owner did not name.
- Why not: the open path must be the approved host file.

### Ship a small seccomp file with default allow

Plain summary: deny socket calls and allow every other call.

- Pros: the argv can name a profile without the host file.
- Cons: the runtime default is stricter. This file would replace it.
- Why not: the host base profile is absent. The spike overlays that file. This slice does not invent a weaker one.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| An unknown grant id leaves the port uncalled | `unknown_grant_does_not_call_port` |
| A stored deny leaves the port uncalled | `owner_deny_does_not_call_port` |
| Approval is per grant id | `approvals_are_per_grant` |
| A symlink that leaves the grant leaves the port uncalled | `symlink_outside_grant_does_not_call_port` |
| A symlink inside the grant leaves the port uncalled | `symlink_inside_grant_does_not_call_port` |
| A full grant id counter returns an error | `grant_id_space_returns_an_error` |
| Only this crate can store an Allow record | `only_the_crate_can_store_an_allow_record` |
| A hard link leaves the port uncalled | `hard_link_does_not_call_port` |
| A FIFO, a socket, and a device leave the port uncalled | `fifo_socket_and_device_are_not_a_file` |
| A missing host file leaves the port uncalled | `missing_host_file_does_not_call_port` |
| A real directory leaves the port uncalled | `real_directory_does_not_call_port` |
| An allowed read opens the file and calls the port once | `allowed_read_calls_container_once` |
| The Wasmtime CLI hold leaves the port uncalled | `wasmtime_cli_does_not_call_port` |
| The container argv has `--network=none` and no `seccomp=` argument | `container_plan_sets_network_none` |

The granted-path rows in `docs/changes/granted-path-hold/specs/sandbox-port/spec.md` still apply.

## 7. Rollout

This slice stays in `meldi-core`. The shell and the page do not call it yet. Archive this delta into `docs/specs/sandbox-port/spec.md` after merge.

## 8. Risks

A check then an open can race. `O_NOFOLLOW` refuses a symlink that appears at the final component before the open. The parent-directory race stays open. These follow-ups stay open: P3-1 / PR3-3 (the first slice that starts a real container must pass the checked fd or re-check the path in the same call; until then that slice is not fit), the parent-directory race (`openat2` / `RESOLVE_BENEATH` and a swap test), `apply_write` Approval (PR3-5), seccomp and the loopback block (PR2-4), and a live container run.

## 9. Architecture lesson

The core stores the approval. It resolves the host file. Then it calls the port. A path that is not the granted file never reaches `SandboxPort`.
