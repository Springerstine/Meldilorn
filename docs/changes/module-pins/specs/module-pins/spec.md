# Spec Delta: module-pins

## Purpose

The page pins the module versions that a profile uses.

## ADDED Requirements

### Requirement: Pin
WHEN the owner pins a module file, THE SYSTEM SHALL store the id, the version, and the SHA-384 digest.

#### Scenario: Pin search
- WHEN the owner pins `search` at version `1`
- THEN the export contains that pin

### Requirement: Import pins
WHEN an imported bundle holds a module pin, THE SYSTEM SHALL save that pin.

#### Scenario: Import a pin
- WHEN the owner imports a bundle with one pin
- THEN the stored profile holds that pin

### Requirement: Save id
WHEN the owner saves a profile, THE SYSTEM SHALL use the bundle id check.

#### Scenario: Home and a space
- WHEN the owner saves `Home` or `My profile`
- THEN the save succeeds
- AND export returns that id

#### Scenario: Bad id
- WHEN the owner saves an id with a newline, a control character, U+202E, a zero-width character, more than 64 bytes, `\`, `:`, `/`, or a leading dot
- THEN the error is `the profile id is not allowed`
- AND the error does not contain the id
- AND nothing is saved

### Requirement: Legacy id
WHEN a stored profile id fails the save check, THE SYSTEM SHALL still list, load, and run that profile.

#### Scenario: Older id
- WHEN the store holds the id `bad:id`
- THEN the profile list contains that id
- AND load returns that id
- AND a save of that id is refused

### Requirement: Run pin check
WHEN a profile has a pin, THE SYSTEM SHALL check that pin before the model call.

#### Scenario: Matching bytes
- WHEN the module bytes match the pin
- THEN the run finishes

#### Scenario: Changed bytes
- WHEN the module bytes differ from the pin
- THEN the error is `the module pin does not match`
- AND the model is not called

#### Scenario: Missing file
- WHEN the module file is missing
- THEN the error is `the module pin does not match`

#### Scenario: Resume pin failure
- WHEN a tool is waiting and the pin no longer matches
- THEN resume returns `the module pin does not match`
- AND a later approve can finish the loop

### Requirement: Import audit
WHEN the shell refuses an import, THE SYSTEM SHALL write one Deny `profile-import` row and SHALL write no Allow row. WHEN the shell accepts an import, THE SYSTEM SHALL write one Allow row before the save. WHEN that save fails, THE SYSTEM SHALL write one Deny row.

#### Scenario: Secret name
- WHEN the bundle holds a secret name
- THEN the audit holds one Deny `profile-import` row
- AND the audit holds no Allow `profile-import` row

#### Scenario: Already saved
- WHEN the profile id is already saved
- THEN the audit holds one Allow row from the first import
- AND the audit holds one Deny row from the second import

#### Scenario: Bad bundle
- WHEN the bundle fails the import check
- THEN the audit holds one Deny `profile-import` row
- AND the audit holds no Allow `profile-import` row
- AND the row does not contain the bundle text

#### Scenario: Audit failure
- WHEN the Allow row cannot be written
- THEN the error is `the audit row was not written`
- AND the profile is not saved

### Requirement: Duplicate pin
WHEN a save names two pins with the same id, THE SYSTEM SHALL refuse the save.

#### Scenario: Two search pins
- WHEN `save_with_pins` receives two pins for `search`
- THEN the save returns a codec error
- AND the stored version count stays the same

### Requirement: Keep mine recovery
WHEN a saved profile holds a foreign lock in the latest version, THE SYSTEM SHALL refuse a save with no choice. WHEN that save names Keep mine, THE SYSTEM SHALL write an empty lock.

#### Scenario: Committed foreign lock
- WHEN `versions/1/profile.lock.json` and the head lock are `{"kept":true}`
- THEN a save with no choice returns a codec error
- AND a save with Keep mine writes `{}`

### Requirement: Pin save audit
WHEN a pin save fails after the Allow row, THE SYSTEM SHALL write one Deny `module-pin` row.

#### Scenario: Failed pin save
- WHEN the head file differs from the latest version
- THEN the audit holds one Allow `module-pin` row
- AND the audit holds one Deny `module-pin` row

### Requirement: Wide test directory
WHEN the owner-directory test makes a wide folder, THE SYSTEM SHALL set mode 0755 on that folder.

#### Scenario: Mode 0755
- WHEN the wide folder is mode 0755
- THEN `Demo::start_at` returns `the owner directory was not accepted`

## MODIFIED Requirements

## REMOVED Requirements
