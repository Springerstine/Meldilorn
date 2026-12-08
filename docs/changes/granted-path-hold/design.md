# Design: Granted-path hold

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-07.
- Related: ADR-0008, ADR-0013, R-SAFE-6, R-SAFE-7. Spike result: `docs/changes/spike-s3-sandbox/result.md`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  ASK["Read grant"] --> CORE{"Core check"}
  CORE -->|Deny, or a host path that is not the approved file| STOP["SandboxPort stays uncalled"]
  CORE -->|Allow| TIER{"Tier hold"}
  TIER -->|ReadOnly| PORT["SandboxPort"]
  TIER -->|NotReadOnly| STOP
```

### 4.2 Components and responsibilities

`meldi-core` lives in the `app/` workspace. ADR-0013 puts the first kernel crate there. The crate takes no Tauri dependency. Spikes stay apart.

The core owns the grant check. In this slice, approval sits on the grant value the caller passes. The open-granted-file slice stores that approval on the core. `SandboxPort` and `plan_granted_path` stay inside the crate. A caller cannot apply a plan without the core. `SandboxPort` receives a plan only after the check passes and only when the hold is `ReadOnly`.

### 4.3 Interfaces and contracts

The mount source is the owner-approved host file stored on the grant. `host_path` must equal that path. A same-name file in another directory is not that path. A trailing slash is a directory form. The core refuses both and leaves the port uncalled. The check in this slice is lexical. The open-granted-file slice canonicalizes the host file and reads the file type.

A container plan in this slice recorded `host_file:guest_file:ro`. The later slice returns `NoHandoff`. The adapter does not emit that mount. The recorded plan set these flags. It also sets `--network=none`, `--user 65534:65534`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit=32`, and `--memory=128m`. Those values match the S3 EROFS argv. Spike S3 recorded the read-only volume. Podman and Docker then failed the write with `Read-only file system (os error 30)`. Linux documents EROFS as "Read-only filesystem" (https://man7.org/linux/man-pages/man3/errno.3.html).

A Wasmtime CLI plan would set `--dir` to `host::guest`. The hold is `PathHold::NotReadOnly`. Spike S3 recorded that `wasmtime run --help` shows `--dir` and no read-only switch. The preopen accepted the write. The core returns `HoldNotReadOnly` and does not call the port.

This crate does not run those commands.

### 4.4 Data and state

The manifest stores file rules. Each rule has a path, a read flag, and a write flag. An empty manifest and a duplicate path fail at construction. This slice puts the approval on the grant value the caller passes. The open-granted-file slice stores that approval on the core. `apply_read` then takes a grant id.

Path checks in this slice are lexical. They reject an empty path, a relative path, `:`, whitespace, a comma, `..`, a `.` segment, and a `->` segment. They do not resolve symbolic links. The open-granted-file slice canonicalizes the host file before `SandboxPort`.

### 4.5 Error handling

A deny returns `CoreError::Deny`. The port call count stays 0. A bad path returns `BadPath`. A host path that is not the approved file returns `HostPathNotApproved`. A directory form returns `HostIsDirectory`. A Wasmtime CLI hold returns `HoldNotReadOnly`. A write on a `write: false` rule is `NotInManifest`. A write on a `write: true` rule returns `WritableMountNotInThisSlice`. Each of those paths leaves the port uncalled.

### 4.6 Security and privacy

The core check stays in front of `SandboxPort`. The container hold is read-only by construction. The mount is one file. The Wasmtime CLI hold stays `NotReadOnly`, and the core does not hand that plan to the port. This slice does not open a socket. The container plan sets `--network=none` and no publish flag.

The plan does not pass `--tmpfs`. Podman with `--read-only` still mounts a read-write tmpfs on `/dev`, `/dev/shm`, `/run`, `/tmp`, and `/var/tmp` while `--read-only-tmpfs` stays at its default, true (https://docs.podman.io/en/latest/markdown/podman-run.1.html). The S3 Docker argv did not set `--read-only-tmpfs=false`. This shared plan does not set it either. Those Podman mounts are the remaining writable paths. They are not the granted file.

This slice keeps paths as strings and does not read the host file system. The open-granted-file slice opens one regular host file. Secret values stay out of this crate.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65 when the envelope design is no longer open. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305. Hashes stay SHA-384, SHA-512, or SHA-3.

## 5. Alternatives considered

### Spawn the runtimes in this crate

Plain summary: call Podman, Docker, and Wasmtime from `meldi-core`.

- Pros: the test can show EROFS again.
- Cons: the spike already recorded that result. A bad flag can publish a port. This slice would grow a process runner.
- Why not: the core hands a read-only file plan to `SandboxPort`, or it refuses the tier.

### Mark the Wasmtime CLI plan read-only

Plain summary: set `PathHold::ReadOnly` on `--dir`.

- Pros: one hold for every tier.
- Cons: Spike S3 recorded a successful write through that preopen.
- Why not: the product would claim a fence the CLI does not provide. The core refuses that hold instead.

### Let the caller pass a host directory

Plain summary: mount `host_dir` at a guest directory.

- Pros: one mount covers every file under the directory.
- Cons: `/home/owner/.ssh` can sit in that directory argument while the manifest names one file.
- Why not: the mount source is the approved host file. Any other `host_path` is refused.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| Owner deny leaves the port uncalled | `owner_deny_does_not_call_port` |
| Approval is per grant | `approvals_are_per_grant` |
| A path outside the manifest leaves the port uncalled | `path_outside_manifest_does_not_call_port` |
| A `..` file path leaves the port uncalled | `dotdot_file_does_not_call_port` |
| A `..` host path leaves the port uncalled | `dotdot_host_does_not_call_port` |
| `write: false` leaves the port uncalled | `write_false_does_not_call_port` |
| The host root leaves the port uncalled | `host_root_does_not_call_port` |
| A same-name file in another directory leaves the port uncalled | `same_name_file_in_another_directory_does_not_call_port` |
| A same-name directory leaves the port uncalled | `same_name_directory_does_not_call_port` |
| An unapproved host path leaves the port uncalled | `unapproved_host_path_does_not_call_port` |
| An allowed read returns `NoHandoff`. The adapter does not emit the mount | `allowed_read_calls_container_once` |
| The adapter error follows a passed check | `adapter_error_follows_the_check` |
| A manifest path with `..` is refused | `manifest_rejects_dotdot` |
| A relative path passed to the planner is a bad path | `lexical_miss_is_hold_bad_path` |
| The Wasmtime CLI hold leaves the port uncalled | `wasmtime_cli_does_not_call_port` |
| The Wasmtime CLI hold is `NotReadOnly` | `wasmtime_cli_hold_is_not_read_only` |
| The container plan sets `--network=none` and no other network flag | `container_plan_sets_network_none` |
| Empty, relative, `:`, whitespace, and comma paths leave the port uncalled | `empty_path_does_not_call_port`, `relative_path_does_not_call_port`, `colon_path_does_not_call_port`, `whitespace_path_does_not_call_port`, `comma_path_does_not_call_port` |
| A symlink-looking path leaves the port uncalled | `symlink_looking_path_does_not_call_port` |
| An empty manifest is refused | `empty_manifest_is_refused` |
| A duplicate manifest is refused | `duplicate_manifest_is_refused` |
| A writable rule still has no writable mount | `write_true_does_not_call_port` |
| The crate sources do not open a socket | `crate_sources_do_not_open_a_socket` |

## 7. Rollout

This slice adds `meldi-core`. The shell and the page do not call it yet. Archive this delta into `docs/specs/sandbox-port/spec.md` after merge.

## 8. Risks

The Wasmtime CLI hold records the missing read-only switch. The core does not apply that plan. A later adapter must open the file with no write right before a Wasmtime path can run. Podman can still mount its default tmpfs. Those mounts are not the granted file.

## 9. Architecture lesson

The core checks the grant, then the hold. A container mounts the granted file read-only. A hold that is not read-only never reaches `SandboxPort`.
