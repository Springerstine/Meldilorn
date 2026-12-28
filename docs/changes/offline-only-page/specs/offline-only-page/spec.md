# Spec Delta: offline-only-page

## Purpose

The owner can mark a profile offline only. The core blocks module network access. The page shows which modules need the network before a run.

## ADDED Requirements

### Requirement: Save the offline-only flag
WHEN the owner saves a profile with Stay on this computer set, THE SYSTEM SHALL write `offline_only` true in that profile version. WHEN the owner opens that profile, THE SYSTEM SHALL show the saved value.

#### Scenario: Save true and open
- WHEN the owner saves `home` with offline only true
- THEN the stored profile has `offline_only` true
- AND the page shows the checkbox set

### Requirement: Missing field loads as false
WHEN a profile file has no `offline_only` field, THE SYSTEM SHALL load the profile AND SHALL treat the flag as false.

#### Scenario: Old file
- WHEN the codec reads a profile with the five old keys
- THEN the load succeeds
- AND `offline_only` is false

### Requirement: Stored true is not dropped
WHEN a stored profile has `offline_only` true, THE SYSTEM SHALL keep that value through version history, rollback, copy, export, import, Keep mine, Keep theirs, and Save as copy.

#### Scenario: Round trip
- WHEN a profile with `offline_only` true is saved, copied, exported, imported, and rolled back
- THEN each loaded profile still has `offline_only` true

### Requirement: Core denies a network grant
WHILE a profile is offline only, WHEN a module asks for a network grant, THE SYSTEM SHALL deny the grant AND SHALL write one Deny audit row.

#### Scenario: Offline grant
- WHEN `check_network_grant` runs with offline only true
- THEN the result is a deny
- AND the audit action is `offline-network`

### Requirement: Local models still run
WHILE a profile is offline only, WHEN a run calls a local model on loopback, THE SYSTEM SHALL allow that call.

#### Scenario: Loopback run
- WHEN an offline-only profile runs against a loopback model server
- THEN the run is not refused for network access

### Requirement: Readiness before a run
WHEN the owner opens a profile, THE SYSTEM SHALL show each module that needs the network in plain words before a run.

#### Scenario: Local profile
- WHEN a profile uses a local model and the note tools
- THEN the readiness text says that no module needs the network

#### Scenario: Unknown tool
- WHEN a profile names a tool that is not a note tool
- THEN the readiness list names that tool

## MODIFIED Requirements

## REMOVED Requirements
