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
WHEN a stored profile has `offline_only` true, THE SYSTEM SHALL keep that value through version history, copy, export, import, Keep mine, Keep theirs, and Save as copy. WHEN the current flag is true AND the owner rolls back to a version whose flag is false or whose field is absent, THE SYSTEM SHALL write the new version with `offline_only` true. WHEN the current flag is false, OR the old version already has true, THE SYSTEM SHALL restore the exact old bytes. WHEN the current flag cannot be read, THE SYSTEM SHALL stop the rollback.

#### Scenario: Round trip
- WHEN a profile with `offline_only` true is saved, copied, exported, and imported
- THEN each loaded profile still has `offline_only` true

#### Scenario: Rollback keeps offline only on
- WHEN version 1 has `offline_only` false AND version 2 has `offline_only` true
- AND the owner rolls back to version 1
- THEN the new version has `offline_only` true
- AND the other restored fields match version 1
- AND the lock bytes match version 1

### Requirement: Run and resume refuse a non-local path
WHILE a profile is offline only, WHEN a run or a resume would call a host that is not loopback, or would use a tool that is not a note tool, THE SYSTEM SHALL refuse the call AND SHALL write one Deny audit row. THE SYSTEM SHALL keep `check_network_grant` as a hook for a later module network grant. THE SYSTEM SHALL NOT claim that `Core` calls that hook in its approval path.

#### Scenario: Offline refusal
- WHEN an offline-only profile names a tool that is not a note tool
- AND the owner runs that profile
- THEN the run is refused
- AND the audit action is `offline-network`

#### Scenario: Offline resume refusal
- WHEN a run pauses on `read_note`
- AND the saved profile then names `fetch_page` with offline only true
- THEN the resume is refused
- AND the audit action is `offline-network`

#### Scenario: Pause cleared on save
- WHEN a run pauses
- AND the owner saves that profile with offline only true
- THEN a resume finds no waiting tool

### Requirement: Local models still run
WHILE a profile is offline only, WHEN a run calls a local model on loopback, THE SYSTEM SHALL allow that call.

#### Scenario: Loopback run
- WHEN an offline-only profile runs against a loopback model server
- THEN the run is not refused for network access

### Requirement: Page shows the saved flag
WHEN a rollback, a copy, or an import finishes, THE SYSTEM SHALL show the saved flag and the readiness of the open name. WHEN the owner types a name that matches a saved row, THE SYSTEM SHALL show that row's saved flag and readiness. WHEN the typed name is not a saved row AND the owner set the box by hand, THE SYSTEM SHALL show that hand-set value. WHEN the typed name is not a saved row AND the owner did not set the box by hand, THE SYSTEM SHALL show the flag off. WHEN the owner opens a profile from the list, THE SYSTEM SHALL clear the hand-set value. WHEN the typed name is not a saved row, THE SYSTEM SHALL say that the network list appears after a save. WHEN the page loads and no profile is open, THE SYSTEM SHALL say that the network list appears after a save.

#### Scenario: Typed saved name
- WHEN the saved list holds `home` with offline only true
- AND the typed name is `home`
- THEN the shown flag is true

#### Scenario: Hand tick on a new name
- WHEN the owner ticks Stay on this computer
- AND the typed name is not in the saved list
- THEN the shown flag stays true

#### Scenario: Opened flag on a new name
- WHEN the owner opens a saved profile whose flag is true
- AND the owner types a name that is not saved
- THEN the shown flag is false

#### Scenario: Hand tick through a saved name
- WHEN the saved list holds `home` with offline only false
- AND the owner ticks Stay on this computer
- AND the owner types `h`, `ho`, `hom`, `home`, `home2`
- THEN the shown flag at `home` is false
- AND the shown flag at `home2` is true

#### Scenario: Page load readiness
- WHEN the page loads and no profile is open
- THEN the readiness text says that the network list appears after a save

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
