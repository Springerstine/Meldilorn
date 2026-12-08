# Spec Delta: sandbox-port

## Purpose

Container binding fails closed. The core emits no mount. No checked-fd handoff exists yet. P3-1 / PR3-3 stays open.

## ADDED Requirements

### Requirement: Container binding fails closed

WHEN the tier is the container AND the build target is Linux or Android, THE SYSTEM SHALL return `NoHandoff` AND SHALL NOT emit a mount AND SHALL leave the apply count at 0. WHEN the build target is macOS, THE SYSTEM SHALL return `NoHandoff` on that explicit path AND SHALL NOT emit a mount.

#### Scenario: Linux or Android fails closed

- WHEN the build target is Linux or Android
- AND the stored approval is allow
- AND the host file is a regular file
- THEN `container_bind_fails_closed_on_linux` passes
- AND the error is `NoHandoff`
- AND the apply count is 0
- AND the plan has no mount argument

#### Scenario: macOS fails closed

- WHEN the build target is macOS
- AND the stored approval is allow
- AND the host file is a regular file
- THEN `container_bind_fails_closed_on_macos` passes
- AND the error is `NoHandoff`
- AND the apply count is 0
- AND the plan has no mount argument

### Requirement: A cloned plan cannot keep an fd number

WHEN the core opens a granted file, THE SYSTEM SHALL keep the fd in a non-`Clone` owner AND SHALL NOT store an fd number in `PathHoldPlan`. `PathHoldPlan` SHALL NOT implement `Clone`. The open file SHALL stay open across the failed bind.

#### Scenario: Stale or cloned plan

- WHEN the open file stays open across the failed bind
- THEN `stale_or_cloned_plan_has_no_fd_number` passes
- AND the plan arguments contain no fd path
- AND `PathHoldPlan` does not implement `Clone`

### Requirement: Adapter detail stays out of CoreError

WHEN a sandbox adapter returns an error, THE SYSTEM SHALL return a fixed adapter message AND SHALL NOT store that error string on `CoreError::Adapter`. The adapter error text SHALL be `no handoff`.

#### Scenario: Redacted adapter error

- WHEN the adapter is called after the file check
- THEN `adapter_error_follows_the_check` passes
- AND the adapter error text is `no handoff`
- AND the display text does not contain the host path

### Requirement: Path values are not Debug

WHEN code in this crate formats a value, THE SYSTEM SHALL NOT format `FileRule`, `Manifest`, `PathHoldPlan`, or `OpenedGrant` with `Debug`. Those values hold host paths. The types SHALL NOT implement `Debug`.

#### Scenario: No Debug log

- WHEN the crate sources are scanned
- THEN `sources_do_not_debug_log_path_holders` passes

### Requirement: Canonical prefix, root, and case

WHEN `canonical_matches` compares `/a/bc` with grant root `/a/b`, THE SYSTEM SHALL return false. WHEN the canonical path is the root, THE SYSTEM SHALL return false. WHEN the canonical path differs only by case, THE SYSTEM SHALL return false. A case-only mismatch on a case-insensitive file system fails closed.

#### Scenario: Prefix, root, and case

- WHEN the tests call `canonical_matches`
- THEN `canonical_prefix_and_root_do_not_match` passes
- AND `case_only_mismatch_fails_closed` passes
- AND each compare returns false

### Requirement: No ELOOP variant

WHEN `canonicalize` fails because of a symlink loop, THE SYSTEM SHALL return `HostFileUnreadable` AND SHALL leave the apply count at 0. THE SYSTEM SHALL NOT map ELOOP to its own error.

#### Scenario: Parent symlink loop

- WHEN a parent directory is a symlink to itself
- THEN `parent_symlink_loop_is_unreadable` passes
- AND the error is `HostFileUnreadable`
- AND the apply count is 0

## MODIFIED Requirements

### Requirement: Container holds the granted file read-only

WHEN the tier is the container, THE SYSTEM SHALL NOT call `SandboxPort` with a mount AND SHALL return `NoHandoff`. Runtime argv construction SHALL stay in the adapter. The adapter SHALL NOT emit a mount until a spike proves a handoff. The adapter SHALL NOT emit `host_file:guest_file:ro`.

#### Scenario: No container mount

- WHEN the stored approval is allow
- AND the tier is the container
- AND the host file is a regular file
- THEN `container_bind_fails_closed_on_linux` passes on Linux or Android
- AND `container_bind_fails_closed_on_macos` passes on macOS
- AND the error is `NoHandoff`
- AND the apply count is 0

### Requirement: The canonical path matches the walked path

WHEN the canonical path is outside the grant root OR the canonical path is not the walked path, THE SYSTEM SHALL return `CanonicalPathOutside` AND SHALL leave the apply count at 0. The parent-symlink branch SHALL compare the canonicalize result. It SHALL NOT drop that result. The inode seam SHALL stay test-only.

#### Scenario: Canonical compare

- WHEN `canonical_matches` compares `/a/bc` with grant root `/a/b`
- AND WHEN it compares the root with the root
- AND WHEN the path differs only by case
- THEN `canonical_prefix_and_root_do_not_match` passes
- AND `case_only_mismatch_fails_closed` passes
- AND each compare returns false

#### Scenario: Parent symlink loop

- WHEN a parent directory is a symlink to itself
- THEN `parent_symlink_loop_is_unreadable` passes
- AND the error is `HostFileUnreadable`
- AND the apply count is 0

#### Scenario: Inode change

- WHEN the file is swapped after the walk and before the open
- THEN `inode_change_does_not_call_port` passes
- AND the error is `HostInodeChanged`
- AND the apply count is 0

The container row is the requirement below.

### Requirement: Open one regular file

WHEN the approval is allow AND the tier is the container AND the host file is a regular file, THE SYSTEM SHALL return `NoHandoff` AND SHALL leave the apply count at 0 AND SHALL NOT emit a mount.

#### Scenario: Allowed container read

- WHEN the stored approval is allow
- AND the tier is the container
- AND the host file is a regular file
- THEN `allowed_read_calls_container_once` passes
- AND the error is `NoHandoff`
- AND the apply count is 0

## REMOVED Requirements

### Requirement: The container volume uses the checked fd

The round-1 text said the volume source is the checked fd and the apply count is 1. Binding fails closed until a proven handoff exists.
