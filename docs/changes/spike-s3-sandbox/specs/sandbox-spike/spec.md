# Spec Delta: sandbox-spike

## Purpose

Sketch `SandboxPort` for spike S3. The tiers use one manifest fixture. The result records each tested field. A test does not prove a field the log does not show. Keep the product adapter out of this spike.

## ADDED Requirements

### Requirement: Core check before the adapter

WHEN the owner approval is deny, OR the grant is outside the manifest, THE SYSTEM SHALL deny the grant and SHALL leave the adapter call count at 0.

#### Scenario: Owner deny

- WHEN the approval is deny
- AND the path is `/granted/ok.txt`
- THEN `owner_deny_does_not_call_adapter` passes
- AND the spy apply count is 0
- AND the spy start count is 0

#### Scenario: Path outside the manifest

- WHEN the path is `/secret/no.txt`
- THEN `path_outside_manifest_does_not_call_adapter` passes
- AND the spy apply count is 0

#### Scenario: Parent directory segment

- WHEN the path contains `..`
- THEN `dotdot_does_not_call_adapter` passes
- AND the spy apply count is 0

#### Scenario: Network with network none

- WHEN the manifest network is `none`
- AND the grant is a network host
- THEN `network_none_does_not_call_adapter` passes
- AND the spy apply count is 0

#### Scenario: Shell false

- WHEN the manifest shell flag is false
- THEN `shell_false_does_not_call_adapter` passes
- AND the spy apply count is 0

#### Scenario: Unknown secret name

- WHEN the secret name is not in the manifest
- THEN `unknown_secret_does_not_call_adapter` passes
- AND the spy apply count is 0

#### Scenario: Write when write is false

- WHEN the file rule has write false
- THEN `write_false_does_not_call_adapter` passes
- AND the spy apply count is 0

### Requirement: Allowed grant calls the adapter once

WHEN the approval is allow AND the read path is in the manifest, THE SYSTEM SHALL call the adapter once.

#### Scenario: Allowed read

- WHEN the path is `/granted/ok.txt`
- THEN `allowed_read_calls_adapter_once` passes
- AND the spy apply count is 1

#### Scenario: Start

- WHEN the fixture manifest is allowed
- THEN `allowed_manifest_starts_once` passes
- AND the spy start count is 1

### Requirement: Recorded fields

WHEN a tier runs the fixture module, THE SYSTEM SHALL record each probe field. A write to `/granted/ok.txt` is the write:false check. Podman and Docker SHALL fail that write. Wasmtime SHALL record the write result. A successful Wasmtime write is a finding. The record SHALL name the denial source. The record SHALL NOT say the whole manifest is enforced.

#### Scenario: Three tiers

- WHEN `tiers_record_each_field` runs
- THEN the granted body is `s3-ok`
- AND Podman and Docker write_ok is false
- AND each host listen difference is empty

### Requirement: Network none loopback

WHEN a container tier uses `--network=none` and does not deny socket calls, THE SYSTEM SHALL record the loopback bind result. The container argv SHALL include `--user`.

#### Scenario: Loopback rows

- WHEN the network-none rows run
- THEN each argv contains `--network=none` and `--user`
- AND each argv has no `seccomp=` argument

### Requirement: JSON-RPC stdio round trip

WHEN a tier runs the probe, THE SYSTEM SHALL send one JSON-RPC 2.0 request on stdin and SHALL read one JSON-RPC 2.0 response on stdout. The response id SHALL be 1.

#### Scenario: Probe request shape

- WHEN a test builds the probe request
- THEN `probe_request_is_jsonrpc_2` passes
- AND the recorded tier rows have `jsonrpc_ok` true

### Requirement: No listen flag

WHEN the spike builds a tier command, THE SYSTEM SHALL omit listen flags. The Wasmtime argv SHALL deny guest network. The container argv SHALL set `--network=none`.

#### Scenario: Argv

- WHEN `wasmtime_argv_denies_network_and_has_no_listen` runs
- AND `container_argv_has_no_publish_and_uses_network_none` runs
- THEN both tests pass

## MODIFIED Requirements

None.

## REMOVED Requirements

None.
