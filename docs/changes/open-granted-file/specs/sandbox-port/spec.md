# Spec Delta: sandbox-port

## Purpose

The core stores the read approval. `apply_read` takes a grant id. The core canonicalizes one host file and opens that regular file before `SandboxPort`.

## ADDED Requirements

### Requirement: The core stores the read approval

WHEN the owner records a read decision, THE SYSTEM SHALL store that decision on the core. `record_read` SHALL be crate-private. Only this crate SHALL store an Allow record. `apply_read` SHALL take the grant id. A caller SHALL NOT pass the approval into `apply_read`.

#### Scenario: Crate-private record

- WHEN the source of `record_read` is read
- THEN `only_the_crate_can_store_an_allow_record` passes
- AND the function is `pub(crate)`

#### Scenario: Grant id space is full

- WHEN the next grant id cannot advance
- THEN `grant_id_space_returns_an_error` passes
- AND the error is `GrantIdsExhausted`
- AND the apply count is 0

#### Scenario: Unknown grant id

- WHEN the grant id is not stored
- THEN `unknown_grant_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Stored deny

- WHEN the stored approval is deny
- THEN `owner_deny_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Approval is per grant id

- WHEN one stored grant is deny and a later stored grant on the same core is allow
- THEN `approvals_are_per_grant` passes
- AND the deny leaves the apply count at 0
- AND the allow calls the port once

### Requirement: Canonicalize before the port

WHEN the hold is read-only, THE SYSTEM SHALL canonicalize the approved host file before `SandboxPort`. The grant directory is the parent of that file.

#### Scenario: Symlink leaves the grant

- WHEN the approved host file is a symlink
- AND the target resolves outside the grant directory
- THEN `symlink_outside_grant_does_not_call_port` passes
- AND the error is `SymlinkLeavesGrant`
- AND the apply count is 0

#### Scenario: Symlink inside the grant

- WHEN the approved host file is a symlink
- AND the target stays in the grant directory
- AND the target is not the granted file
- THEN `symlink_inside_grant_does_not_call_port` passes
- AND the error is `SymlinkInsideGrant`
- AND the apply count is 0

#### Scenario: Missing host file

- WHEN the approved host file is missing
- THEN `missing_host_file_does_not_call_port` passes
- AND the error is `HostFileMissing`
- AND the apply count is 0

### Requirement: Refuse a directory by file type

WHEN the approved host path is a directory, THE SYSTEM SHALL refuse it AND SHALL leave the `SandboxPort` apply count at 0. The check reads the file type. A trailing slash is not the only check.

#### Scenario: Real directory

- WHEN the host path has no trailing slash
- AND the path is a directory
- THEN `real_directory_does_not_call_port` passes
- AND the error is `HostIsDirectory`
- AND the apply count is 0

### Requirement: Refuse a hard link and a non-regular file

WHEN the host path is a FIFO, a socket, or a device, THE SYSTEM SHALL return `HostNotAFile` AND SHALL leave the apply count at 0. WHEN a regular file has more than one name, THE SYSTEM SHALL return `HostHasHardLink` AND SHALL leave the apply count at 0. On Linux the open SHALL set `O_NONBLOCK` so a FIFO open returns at once.

#### Scenario: FIFO, socket, device, and hard link

- WHEN the host path is a FIFO, a socket, or `/dev/null`
- THEN `fifo_socket_and_device_are_not_a_file` passes
- AND each error is `HostNotAFile`
- AND the FIFO open returns in under 2 seconds
- WHEN the host file has a second hard link
- THEN `hard_link_does_not_call_port` passes
- AND the error is `HostHasHardLink`

Supported platforms: Linux full (`O_NOFOLLOW` plus dev and inode). macOS: inode check only, no `O_NOFOLLOW`. Windows: not supported or verified.

### Requirement: Open one regular file

WHEN the canonical path is the approved host file AND the file type is a regular file AND the hold is read-only, THE SYSTEM SHALL open that file read-only AND SHALL call `SandboxPort` once.

#### Scenario: Allowed container read

- WHEN the stored approval is allow
- AND the tier is the container
- AND the host file is a regular file
- THEN `allowed_read_calls_container_once` passes
- AND the apply count is 1
- AND the opened file reads the bytes that were written
- AND a write on that file fails

### Requirement: No seccomp stand-in

WHEN the host base profile `/usr/share/containers/seccomp.json` is absent, THE SYSTEM SHALL leave `seccomp=` out of the container argv. THE SYSTEM SHALL keep `--network=none`. THE SYSTEM SHALL make no loopback-block claim.

#### Scenario: Network none without seccomp

- WHEN the tier is the container
- THEN `container_plan_sets_network_none` passes
- AND the only network argument is `--network=none`
- AND no argument contains `seccomp`

## MODIFIED Requirements

### Requirement: Wasmtime CLI does not call SandboxPort

The Wasmtime CLI hold stays `PathHold::NotReadOnly`. The core returns `HoldNotReadOnly` before the file check. The port stays uncalled. `wasmtime_cli_does_not_call_port` covers this row.

## REMOVED Requirements
