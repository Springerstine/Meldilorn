# Spec Delta: sandbox-port

## Purpose

The core stores the read approval. `apply_read` takes a grant id. The core canonicalizes one host file and opens that regular file before `SandboxPort`.

## ADDED Requirements

### Requirement: The core stores the read approval

WHEN the owner records a read decision, THE SYSTEM SHALL store that decision on the core. `apply_read` SHALL take the grant id. A caller SHALL NOT pass the approval into `apply_read`.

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

#### Scenario: Canonical path is not the granted file

- WHEN the approved host file is a symlink
- AND the target stays in the grant directory
- AND the target is not the granted file
- THEN `canonical_path_outside_file_does_not_call_port` passes
- AND the error is `CanonicalPathOutside`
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
