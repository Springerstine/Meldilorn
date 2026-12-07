# Design: Granted-path hold

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-07.
- Owner: Dev Security. Reviewers: Dev Architect.
- Related: ADR-0008, ADR-0013, R-SAFE-6, R-SAFE-7. Spike result: `docs/changes/spike-s3-sandbox/result.md`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  ASK["Read grant"] --> CORE{"Core check"}
  CORE -->|Deny| STOP["SandboxPort stays uncalled"]
  CORE -->|Allow| TIER{"Tier"}
  TIER -->|Container| RO["Read-only volume"]
  TIER -->|Wasmtime CLI| CLI["PathHold NotReadOnly"]
  RO --> PORT["SandboxPort"]
  CLI --> PORT
```

### 4.2 Components and responsibilities

`meldi-core` lives in the `app/` workspace. ADR-0013 puts the first kernel crate there. The crate takes no Tauri dependency. Spikes stay apart.

The core owns the grant check. `SandboxPort` receives a plan only after that check passes. The plan owns the hold. A caller cannot pass a read-only flag. The tier chooses the hold.

### 4.3 Interfaces and contracts

A container plan sets `--read-only` and one volume `host:guest:ro`. Spike S3 recorded those flags. Podman and Docker then failed the write with `Read-only file system (os error 30)`. Linux documents EROFS as "Read-only filesystem" (https://man7.org/linux/man-pages/man3/errno.3.html).

A Wasmtime CLI plan sets `--dir` to `host::guest`. The hold is `PathHold::NotReadOnly`. Spike S3 recorded that `wasmtime run --help` shows `--dir` and no read-only switch. The preopen accepted the write.

This crate does not run those commands. The flags are the contract. A later slice can spawn a runtime after Dev Security reviews that command.

### 4.4 Data and state

The manifest stores file rules. Each rule has a path, a read flag, and a write flag. The granted path has a host directory and a guest directory. The file path must sit under the guest directory. The core keeps no mount cache.

### 4.5 Error handling

A deny returns `CoreError::Deny`. The port call count stays 0. A bad path, a `..` segment, and the host root `/` are bad paths. A write on a `write: false` rule is `NotInManifest`. A write on a `write: true` rule returns `WritableMountNotInThisSlice`. That path still leaves the port uncalled.

### 4.6 Security and privacy

The core check stays in front of `SandboxPort`. The container hold is read-only by construction. The Wasmtime CLI plan must stay `NotReadOnly` until an adapter opens the directory with no write right. This slice does not open a socket. The plan has no publish flag and no network flag. Paths are strings. The crate does not read the host file system. Secret values stay out of this crate.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` and TLS 1.3 only. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65 when the envelope design is no longer open. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305. Hashes stay SHA-384 or stronger.

## 5. Alternatives considered

### Spawn the runtimes in this crate

Plain summary: call Podman, Docker, and Wasmtime from `meldi-core`.

- Pros: the test can show EROFS again.
- Cons: the spike already recorded that result. A bad flag can publish a port. This slice would grow a process runner.
- Why not: the smallest step is the hold the core hands to `SandboxPort`.

### Mark the Wasmtime CLI plan read-only

Plain summary: set `PathHold::ReadOnly` on `--dir`.

- Pros: one hold for every tier.
- Cons: Spike S3 recorded a successful write through that preopen.
- Why not: the product would claim a fence the CLI does not provide.

### Let the caller pass a read-only flag

Plain summary: `plan_granted_path(tier, path, read_only)`.

- Pros: one function can emit `:rw` later.
- Cons: a caller can mark the CLI read-only or mark the container writable.
- Why not: the tier must choose the hold.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| Owner deny leaves the port uncalled | `owner_deny_does_not_call_port` |
| A path outside the manifest leaves the port uncalled | `path_outside_manifest_does_not_call_port` |
| A `..` file path leaves the port uncalled | `dotdot_file_does_not_call_port` |
| A `..` host path leaves the port uncalled | `dotdot_host_does_not_call_port` |
| `write: false` leaves the port uncalled | `write_false_does_not_call_port` |
| A file outside the guest directory leaves the port uncalled | `file_outside_guest_dir_does_not_call_port` |
| The host root leaves the port uncalled | `host_root_does_not_call_port` |
| An allowed read calls the container port once with a read-only plan | `allowed_read_calls_container_once` |
| An allowed read calls the Wasmtime CLI port once with `NotReadOnly` | `allowed_read_calls_wasmtime_cli_once` |
| The container volume ends with `:ro` | `container_plan_holds_the_path_read_only` |
| The Wasmtime CLI plan has `--dir` and no read-only flag | `wasmtime_cli_plan_records_not_read_only` |
| Plans omit publish and network flags | `plans_omit_publish_and_network` |
| A writable rule still has no writable mount | `write_true_does_not_call_port` |
| The crate sources do not open a socket | `crate_sources_do_not_open_a_socket` |

## 7. Rollout

This slice adds `meldi-core`. The shell and the page do not call it yet. Archive this delta into `docs/specs/sandbox-port/spec.md` after merge.

## 8. Risks

The Wasmtime CLI plan tells the truth about the missing read-only switch. It does not close that gap. A later adapter must open the directory with no write right. This slice does not claim that adapter exists.

## 9. Architecture lesson

The core checks the grant. The tier then fixes the hold. A container mount of a granted path is read-only. The Wasmtime CLI preopen is not that hold.
