# Spec Delta: profile-versions-page

## Purpose

The page copies a profile, lists its versions, shows a plain diff, and rolls back.

## ADDED Requirements

### Requirement: Copy
WHEN the owner copies the open profile to a new id, THE SYSTEM SHALL save that id with one version and SHALL keep the pins.

#### Scenario: Copy home
- WHEN the owner copies `home` to `home-copy`
- THEN the profile list contains `home-copy`
- AND the copy holds the pin from `home`
- AND the copy history length is 1

#### Scenario: Same id
- WHEN the owner copies a profile onto the same id
- THEN the error is `the copy uses the same profile id`
- AND the error does not contain the id

#### Scenario: Existing id
- WHEN the owner copies onto an id that is already saved
- THEN the error is `the profile is already saved`
- AND the stored copy target stays unchanged
- AND the target profile bytes, lock bytes, and history length stay the same

#### Scenario: Bad copy id
- WHEN the new id fails the save id check
- THEN the error is `the profile id is not allowed`
- AND the error does not contain the id
- AND nothing is saved

### Requirement: Version list
WHEN the owner lists versions of the open profile, THE SYSTEM SHALL return each version id, timestamp, and note. The list SHALL NOT contain profile bytes.

#### Scenario: Two saves
- WHEN the owner saves the same profile twice
- AND one later version has the note `kept`
- THEN the version list contains version 1 and version 2
- AND each row has a timestamp that is not `0`
- AND the list contains the note `kept`
- AND the list does not contain `schema_version`

### Requirement: Plain diff
WHEN the owner asks for the diff between two versions, THE SYSTEM SHALL name each tool that differs. The text SHALL NOT be a raw patch.

#### Scenario: One tool differs
- WHEN two versions differ by one tool
- THEN the diff text is that tool name

### Requirement: Rollback
WHEN the owner rolls back to an earlier version, THE SYSTEM SHALL restore that version as a new version AND SHALL keep the later version.

#### Scenario: Rollback to version 1
- WHEN the owner rolls `home` back to version 1
- THEN the latest profile bytes equal version 1
- AND version 2 still exists

#### Scenario: Outside edit
- WHEN an outside edit is present
- AND the owner rolls back
- THEN the error is `an outside edit stops this save`
- AND the history length stays the same

### Requirement: Copy and rollback audit
WHEN a copy or a rollback starts, THE SYSTEM SHALL write one Allow row before the store write. WHEN that write fails, THE SYSTEM SHALL write one Deny row.

#### Scenario: Failed copy
- WHEN the copy target already exists
- THEN the audit holds one Allow `profile-copy` row
- AND the audit holds one Deny `profile-copy` row

#### Scenario: Failed rollback
- WHEN an outside edit is present
- AND the owner rolls back
- THEN the audit holds one Allow `profile-rollback` row
- AND the audit holds one Deny `profile-rollback` row

### Requirement: Foreign lock page text
WHEN a run or a resume returns `the profile lock is not allowed`, THE SYSTEM SHALL show `The profile lock is not allowed.`

#### Scenario: Lock error
- WHEN the shell text is `the profile lock is not allowed`
- THEN the page text is `The profile lock is not allowed.`
- AND the page text is not `The model did not answer.`

### Requirement: Pin digest round trip
WHEN a pinned profile is exported and imported, THE SYSTEM SHALL keep the SHA-384 digest. WHEN the module bytes are present, THE SYSTEM SHALL accept those bytes against the imported pin.

#### Scenario: Digest after import
- WHEN the owner pins `search`, exports, and imports
- THEN the imported digest equals the digest of the module bytes
- AND `check_pin` accepts those bytes

## MODIFIED Requirements

## REMOVED Requirements
