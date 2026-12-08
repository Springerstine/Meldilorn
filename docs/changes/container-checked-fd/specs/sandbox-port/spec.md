# Spec Delta: sandbox-port

## Purpose

Container binding fails closed. The core emits no mount. No checked-fd handoff exists yet.

## ADDED Requirements

### Requirement: Container binding fails closed

WHEN the tier is the container AND the build target is Linux, THE SYSTEM SHALL return `NoHandoff` AND SHALL NOT emit a mount AND SHALL leave the apply count at 0. WHEN the build target is macOS, THE SYSTEM SHALL return `NoHandoff` on that explicit path AND SHALL NOT emit a mount.

#### Scenario: Linux fails closed

- WHEN the build target is Linux
- AND the stored approval is allow
- AND the host file is a regular file
- THEN `container_bind_fails_closed_on_linux` passes
- AND the error is `NoHandoff`
- AND the apply count is 0

#### Scenario: macOS fails closed

- WHEN the build target is macOS
- AND the stored approval is allow
- AND the host file is a regular file
- THEN `container_bind_fails_closed_on_macos` passes
- AND the error is `NoHandoff`
- AND the apply count is 0

### Requirement: A cloned plan cannot keep an fd number

WHEN the core opens a granted file, THE SYSTEM SHALL keep the fd in a non-`Clone` owner AND SHALL NOT store an fd number in `PathHoldPlan`. `PathHoldPlan` SHALL NOT implement `Clone`.

#### Scenario: Stale or cloned plan

- WHEN the open file is dropped
- THEN `stale_or_cloned_plan_has_no_fd_number` passes
- AND the plan arguments contain no fd path
- AND `PathHoldPlan` does not implement `Clone`

## MODIFIED Requirements

### Requirement: Container holds the granted file read-only

WHEN the tier is the container, THE SYSTEM SHALL NOT call `SandboxPort` with a mount AND SHALL return `NoHandoff`. Runtime argv construction SHALL stay in the adapter. The adapter SHALL NOT emit a mount until a spike proves a handoff.

### Requirement: Open one regular file

WHEN the tier is the container, THE SYSTEM SHALL NOT treat a previous "call the port once" row as the current rule.

WHEN the approval is allow AND the tier is the container AND the host file is a regular file, THE SYSTEM SHALL return `NoHandoff` AND SHALL leave the apply count at 0 AND SHALL NOT emit a mount.

## REMOVED Requirements
