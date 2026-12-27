# Spec Delta: save-conflict-page

## Purpose

The page stops a save on an outside edit and offers Keep mine, Keep theirs, and Save as copy.

## ADDED Requirements

### Requirement: Outside edit stops the page save
WHEN an outside edit is present AND the owner saves with no choice, THE SYSTEM SHALL stop the save AND SHALL offer the labels "Keep mine", "Keep theirs", and "Save as copy" AND SHALL NOT auto-merge.

#### Scenario: No choice
- WHEN the files change after the last version
- AND the owner saves with no choice
- THEN the error is `an outside edit stops this save`
- AND the history does not change
- AND the page labels are "Keep mine", "Keep theirs", and "Save as copy"

### Requirement: Keep mine
WHEN the owner chooses "Keep mine", THE SYSTEM SHALL write the caller profile.

#### Scenario: Keep mine writes the page profile
- WHEN an outside edit is present
- AND the owner chooses "Keep mine"
- THEN the new version has the caller tools

### Requirement: Keep theirs
WHEN the owner chooses "Keep theirs", THE SYSTEM SHALL write the outside bytes.

#### Scenario: Keep theirs writes the outside profile
- WHEN an outside edit is present
- AND the owner chooses "Keep theirs"
- THEN the new version bytes are the outside bytes

### Requirement: Save as copy
WHEN the owner chooses "Save as copy", THE SYSTEM SHALL write a new profile AND SHALL leave the original files in place.

#### Scenario: Save as copy leaves the original
- WHEN an outside edit is present
- AND the owner chooses "Save as copy" with a new id
- THEN the new id has one version
- AND the original history does not change

#### Scenario: Same id
- WHEN the owner chooses "Save as copy" onto the same id
- THEN the error is `the copy uses the same profile id`

#### Scenario: Existing id
- WHEN the owner chooses "Save as copy" onto an id that is already saved
- THEN the error is `the profile is already saved`
- AND the stored target stays unchanged

### Requirement: Failed choice audit
WHEN a save choice write fails, THE SYSTEM SHALL write one Deny row.

#### Scenario: Failed save as copy
- WHEN Save as copy uses an id that is already saved
- THEN the audit has one Allow row and one Deny row for that save

### Requirement: Page keys
WHEN the page calls `save_profile` with a choice, THE SYSTEM SHALL send `saveChoice` and `copyId`.

#### Scenario: CamelCase keys
- WHEN the bind file is read
- THEN it contains `saveChoice` and `copyId`
- AND it does not contain `save_choice` or `copy_id`

## MODIFIED Requirements

### Requirement: Version command keys
WHEN the shell IPC test calls `diff_versions` and `rollback_profile`, THE SYSTEM SHALL accept `fromVersion`, `toVersion`, and `version` AND SHALL return version keys from `list_versions`.

#### Scenario: Diff and rollback keys
- WHEN the IPC test saves two versions
- AND it calls `diff_versions` with `fromVersion` and `toVersion`
- AND it calls `rollback_profile` with `version`
- THEN both calls succeed
- AND the version list contains `"version":`

### Requirement: Rollback pins
WHEN the owner rolls back to an earlier version, THE SYSTEM SHALL restore the pins of that version.

#### Scenario: Earlier pins return
- WHEN version 1 pins one module
- AND version 2 pins a different module
- AND the owner rolls back to version 1
- THEN the pins match version 1
- AND the later version stays in the history

## REMOVED Requirements
