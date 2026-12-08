# Spec Delta: sandbox-port

## Purpose

The core checks a read grant before `SandboxPort`. Approval is on that grant in this slice. A container mounts only the granted file, read-only. A Wasmtime CLI hold is `PathHold::NotReadOnly`, and the port stays uncalled. The open-granted-file delta stores the approval on the core, canonicalizes the host file, and opens that regular file.

## ADDED Requirements

### Requirement: Core check before SandboxPort

WHEN the approval on that grant is deny, OR the file path is outside the manifest, OR the path is not a safe absolute path, THE SYSTEM SHALL deny the grant AND SHALL leave the `SandboxPort` apply count at 0.

#### Scenario: Owner deny

- WHEN the approval on the grant is deny
- AND the file path is `/granted/ok.txt`
- THEN `owner_deny_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Approval is per grant

- WHEN one grant is deny and a later grant on the same core is allow
- THEN `approvals_are_per_grant` passes
- AND the deny leaves the apply count at 0
- AND the allow calls the port once

#### Scenario: Path outside the manifest

- WHEN the file path is `/secret/no.txt`
- THEN `path_outside_manifest_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Parent segment in the file path

- WHEN the file path contains `..`
- THEN `dotdot_file_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Parent segment in the host path

- WHEN the host file path contains `..`
- THEN `dotdot_host_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Host root

- WHEN the host path is `/`
- THEN `host_root_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Lexical path shapes

- WHEN the file path is empty, relative, contains `:`, whitespace, or a comma
- THEN `empty_path_does_not_call_port` passes
- AND `relative_path_does_not_call_port` passes
- AND `colon_path_does_not_call_port` passes
- AND `whitespace_path_does_not_call_port` passes
- AND `comma_path_does_not_call_port` passes
- AND each apply count is 0

#### Scenario: Symlink-looking path

- WHEN the path has a `.` segment or a `->` segment
- THEN `symlink_looking_path_does_not_call_port` passes
- AND the check in this slice stays lexical
- AND the open-granted-file slice canonicalizes the host file before `SandboxPort`

#### Scenario: Empty manifest

- WHEN the manifest has no file rule
- THEN `empty_manifest_is_refused` passes

#### Scenario: Duplicate manifest

- WHEN two rules name the same path
- THEN `duplicate_manifest_is_refused` passes

### Requirement: Write false stays in the core

WHEN a file rule sets write to false AND the core is asked to apply a write, THE SYSTEM SHALL deny the write AND SHALL leave the `SandboxPort` apply count at 0.

#### Scenario: Write false

- WHEN the rule for `/granted/ok.txt` sets write to false
- THEN `write_false_does_not_call_port` passes
- AND the apply count is 0

### Requirement: The mount is the approved host file

WHEN the manifest allows one file, THE SYSTEM SHALL mount `host_path` only when that path is exactly the owner-approved host file on the grant. THE SYSTEM SHALL refuse any other host path. THE SYSTEM SHALL refuse a directory form. THE SYSTEM SHALL leave the `SandboxPort` apply count at 0 for each refusal. The path check in this slice is lexical. The open-granted-file slice reads the file type and canonicalizes the host file.

#### Scenario: Same-name file in another directory

- WHEN the approved host file is `/var/grant/ok.txt`
- AND `host_path` is `/home/owner/.ssh/ok.txt`
- THEN `same_name_file_in_another_directory_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Same-name directory

- WHEN `host_path` is `/home/owner/ok.txt/`
- THEN `same_name_directory_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Unapproved host path

- WHEN `host_path` is not the approved host file
- THEN `unapproved_host_path_does_not_call_port` passes
- AND the apply count is 0

### Requirement: Container holds the granted file read-only

WHEN the core allows a read of one file AND the tier is the container, THE SYSTEM SHALL call `SandboxPort` once with a read-only plan. The volume SHALL be `host_file:guest_file:ro`. The plan SHALL set `--read-only`, `--network=none`, `--user 65534:65534`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit=32`, and `--memory=128m`. The container-checked-fd delta supersedes this mount. Cite `docs/changes/container-checked-fd/specs/sandbox-port/spec.md:52`.

#### Scenario: Allowed container read

- WHEN the approval is allow
- AND the file path is `/granted/ok.txt`
- AND the host file is `/var/grant/ok.txt`
- AND the tier is the container
- THEN `allowed_read_calls_container_once` passes
- AND the apply count is 1
- AND the hold is `ReadOnly`
- AND the volume is `/var/grant/ok.txt:/granted/ok.txt:ro`

#### Scenario: Network none

- WHEN the tier is the container
- THEN `container_plan_sets_network_none` passes
- AND the only network argument is `--network=none`

### Requirement: Wasmtime CLI does not call SandboxPort

WHEN the core allows a read of one file AND the tier is the Wasmtime CLI, THE SYSTEM SHALL return `HoldNotReadOnly` AND SHALL leave the `SandboxPort` apply count at 0. The Wasmtime CLI hold is `PathHold::NotReadOnly`.

#### Scenario: CLI refusal

- WHEN the approval is allow
- AND the tier is the Wasmtime CLI
- THEN `wasmtime_cli_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: CLI hold

- WHEN the tier is the Wasmtime CLI
- THEN `wasmtime_cli_hold_is_not_read_only` passes
- AND the hold is `NotReadOnly`
- AND the plan has no `--read-only` flag

### Requirement: Crate sources open no socket

WHEN this crate is built, THE SYSTEM SHALL keep socket types and process spawn out of the crate sources.

#### Scenario: Source scan

- WHEN the test reads the crate sources
- THEN `crate_sources_do_not_open_a_socket` passes

### Requirement: No writable mount

WHEN a file rule sets write to true AND the core is asked to apply a write, THE SYSTEM SHALL refuse a writable mount AND SHALL leave the `SandboxPort` apply count at 0.

#### Scenario: Write true

- WHEN the rule sets write to true
- THEN `write_true_does_not_call_port` passes
- AND the apply count is 0

## MODIFIED Requirements

## REMOVED Requirements
