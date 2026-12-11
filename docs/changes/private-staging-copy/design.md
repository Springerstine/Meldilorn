# Design: Private staging copy

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: ADR-0019, P3-14 in `docs/design/phase3-build-plan.md`.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  INIT["App startup"] --> SWEEP["Sweep stale files once"]
  FD["Opened grant"] --> COPY["Copy bytes into a new file"]
  COPY --> LIMIT{"Size is within the caller limit"}
  LIMIT -->|Yes| HOLD["Return the staged file"]
  LIMIT -->|No| DELETE["Delete the new file"]
  HOLD --> DROP["Drop deletes the file"]
```

### 4.2 Components and responsibilities

`stage.rs` is the domain. It calls the `StageFs` port. A passed check returns a read-only mount plan. A failed check returns no plan.

The product path is the `StageFs` adapter in `meldi-store` (`HostStageFs`). The shell calls `meldi_store::init_staging`. That call uses the store adapter. `StdStageFs` in `meldi-core` is the in-crate adapter. Core tests call it. It is not the product path.

`stage_checked_fd` reads the open grant. It writes a new file in a per-process directory under the staging directory. That directory has an exclusive lock file. The sweep deletes only a `staged-` name with 32 hex digits, and only in a directory whose lock the sweep can take. A lock held by another process stays. Drop deletes the staged file on a normal return and on unwind. SIGTERM, SIGKILL, abort, and `process::exit` leave the file until the next sweep. The core does not fsync the staged copy.

Profile files and memory files will use the owner data directory as their store root. On Linux the directory is `$XDG_DATA_HOME/meldilorn` when that variable is an absolute path. An empty `XDG_DATA_HOME` is unset. Otherwise the directory is `$HOME/.local/share/meldilorn` (https://specifications.freedesktop.org/basedir-spec/latest/). On Linux the staging directory is `$XDG_RUNTIME_DIR/meldilorn/staging` when that runtime directory is set, absolute, and owner-only (https://specifications.freedesktop.org/basedir-spec/latest/). Otherwise staging is `staging` under the owner data directory. The shell does not use a source-tree path. `init_staging` creates the staging directory at mode `0o700`. The helper lstats each component. A symlink is an error. The shell then sweeps. A sweep error prints `meldi:` plus the opaque error and the process exits with status 1. The shell does not continue.

The directory walk uses the owner-directory helper. That helper lstats each path component. It creates one missing level at a time. A symlink on that path is an error.

### 4.3 Interfaces and contracts

`stage_checked_fd` takes the opened grant, the staging directory, and `max_bytes`. The caller chooses `max_bytes`. This slice does not pick a product byte count.

The copy starts at byte 0 of the fd. The function restores the caller offset. A write to the source after the copy does not change the staged bytes.

`StagedCopy` deletes its file on drop. A failed check deletes a file this call created. The function then returns `StageError`.

### 4.4 Data and state

The staging directory mode is `0o700`. The staged file mode is `0o600`. The file name is `staged-` plus 32 hex characters from `/dev/urandom`. The file has one link.

A crash can leave a file. The next startup sweep deletes a regular file with one link when no live `StagedCopy` holds that path. A symlink, a directory, or a file with more than one link stops the sweep. The sweep deletes nothing in that case.

### 4.5 Error handling

`StageError::TooLarge` means the source is above `max_bytes`. `StageError::Failed` means any other check failed. The cause can be a symlink, a second link, a directory, a missing owner mode, or an I/O error. The variant is opaque on purpose. The text must not carry a path or a file name. Both results leave no new staged file. Neither result emits a mount.

### 4.6 Security and privacy

The staged file is a second object. Its mode is `0o600`. The directory mode is `0o700`. The core does not follow a symlink in the staging directory. The core does not keep a file that has more than one link.

This slice adds no crypto. It adds no endpoint. It adds no listener. Option C stays outside `meldi-core`. `meldi-core` keeps `forbid(unsafe_code)`.

A staged file that passes every check has a read-only mount plan. The plan names the staged path. A failed check returns an error and no plan. `bind_checked_fd` still returns `NoHandoff` for a raw source fd. P3-1 / PR3-3 stays open until a live container run mounts the staged file. P3-14 proves the staged copy and the mount plan. It does not prove a live container mount.

## 5. Alternatives considered

ADR-0019 records Option A, Option B, Option C, and Option D. Zachary approved A with D. This design follows that decision. Option C needs `unsafe`. This crate forbids `unsafe`.

## 6. Testing and acceptance

Each EARS criterion in `specs/private-staging-copy/spec.md` names a test in `app/meldi-core/src/stage.rs`.

## 7. Rollout and migration

No profile migration. No memory migration. The staging directory starts empty.

## 8. Risks and open questions

The byte count stays with the caller. A later slice can choose a product limit.

## Measurement

One host run of `stage_checked_fd` on a 2-byte source printed `measured_stage_copy_us=2851`. This is one sample. It is not a median. It is not a product target.

## 9. Architecture lesson

Portable and verifiable first. Per-platform speedups later.
