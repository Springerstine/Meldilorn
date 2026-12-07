# Spec Delta: sandbox-port

## Purpose

The core checks a read grant before `SandboxPort`. A container holds the granted path read-only. The Wasmtime CLI plan records `PathHold::NotReadOnly`.

## ADDED Requirements

### Requirement: Core check before SandboxPort

WHEN the owner approval is deny, OR the file path is outside the manifest, OR the path is not a safe absolute path, THE SYSTEM SHALL deny the grant AND SHALL leave the `SandboxPort` apply count at 0.

#### Scenario: Owner deny

- WHEN the approval is deny
- AND the file path is `/granted/ok.txt`
- THEN `owner_deny_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Path outside the manifest

- WHEN the file path is `/secret/no.txt`
- THEN `path_outside_manifest_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Parent segment in the file path

- WHEN the file path contains `..`
- THEN `dotdot_file_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Parent segment in the host path

- WHEN the host directory contains `..`
- THEN `dotdot_host_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: File outside the guest directory

- WHEN the file path is outside the guest directory
- THEN `file_outside_guest_dir_does_not_call_port` passes
- AND the apply count is 0

#### Scenario: Host root

- WHEN the host directory is `/`
- THEN `host_root_does_not_call_port` passes
- AND the apply count is 0

### Requirement: Write false stays in the core

WHEN a file rule sets write to false AND the core is asked to apply a write, THE SYSTEM SHALL deny the write AND SHALL leave the `SandboxPort` apply count at 0.

#### Scenario: Write false

- WHEN the rule for `/granted/ok.txt` sets write to false
- THEN `write_false_does_not_call_port` passes
- AND the apply count is 0

### Requirement: Container holds the granted path read-only

WHEN the core allows a read of a file under the guest directory AND the tier is the container, THE SYSTEM SHALL call `SandboxPort` once with a read-only plan. The plan SHALL set `--read-only`. The volume SHALL be `host:guest:ro`.

#### Scenario: Allowed container read

- WHEN the approval is allow
- AND the file path is `/granted/ok.txt`
- AND the tier is the container
- THEN `allowed_read_calls_container_once` passes
- AND the apply count is 1
- AND the hold is `ReadOnly`

#### Scenario: Volume suffix

- WHEN the tier is the container
- THEN `container_plan_holds_the_path_read_only` passes
- AND the volume is `/var/grant:/granted:ro`

### Requirement: Wasmtime CLI records NotReadOnly

WHEN the core allows a read of a file under the guest directory AND the tier is the Wasmtime CLI, THE SYSTEM SHALL call `SandboxPort` once with `PathHold::NotReadOnly`. The plan SHALL set `--dir` to `host::guest`. The plan SHALL omit a read-only flag.

#### Scenario: Allowed Wasmtime CLI read

- WHEN the approval is allow
- AND the tier is the Wasmtime CLI
- THEN `allowed_read_calls_wasmtime_cli_once` passes
- AND the hold is `NotReadOnly`

#### Scenario: CLI flags

- WHEN the tier is the Wasmtime CLI
- THEN `wasmtime_cli_plan_records_not_read_only` passes
- AND the first arg is `--dir`
- AND the preopen is `/var/grant::/granted`

### Requirement: Plans omit publish and network

WHEN the core builds a granted-path plan, THE SYSTEM SHALL omit publish flags, network flags, and bind addresses.

#### Scenario: Both tiers

- WHEN the plan is built for the container or the Wasmtime CLI
- THEN `plans_omit_publish_and_network` passes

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
