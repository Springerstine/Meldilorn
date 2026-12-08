# Spec Delta: sandbox-port

## Purpose

The container volume source is the checked fd. The same call re-checks that path. The bare host path is not the volume argument.

## ADDED Requirements

### Requirement: The container volume uses the checked fd

WHEN the core opens a granted file for a container hold, THE SYSTEM SHALL set the volume source to the checked fd path AND SHALL re-check that path in the same call. An example path is `/proc/self/fd/N`. THE SYSTEM SHALL NOT put the bare host path in the volume argument.

#### Scenario: Checked fd volume

- WHEN the stored approval is allow
- AND the tier is the container
- AND the host file is a regular file
- THEN `container_volume_uses_checked_fd` passes
- AND the volume source is a checked fd path
- AND the volume argument is not the bare host path
- AND the apply count is 1

#### Scenario: Unbound plan has no host path

- WHEN the container plan is built before the fd bind
- THEN `unbound_container_plan_omits_the_host_path` passes
- AND no argument contains the host path

### Requirement: Adapter detail stays out of CoreError

WHEN a sandbox adapter returns an error, THE SYSTEM SHALL return `CoreError::Adapter` AND SHALL NOT store that error string.

#### Scenario: Redacted adapter error

- WHEN the adapter returns text after the file check
- THEN `adapter_error_follows_the_check` passes
- AND the error is `Adapter`
- AND the display text does not contain the adapter string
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

### Requirement: The canonical path matches the walked path

The parent-symlink branch compares the canonicalize result. It does not drop that result. The inode seam is test-only. A production build does not compile it.

## REMOVED Requirements
