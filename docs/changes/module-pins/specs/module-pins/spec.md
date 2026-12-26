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

### Requirement: Import audit
WHEN the shell refuses an import, THE SYSTEM SHALL write one Deny `profile-import` row and SHALL write no Allow row.

#### Scenario: Secret name
- WHEN the bundle holds a secret name
- THEN the audit holds one Deny `profile-import` row
- AND the audit holds no Allow `profile-import` row

#### Scenario: Already saved
- WHEN the profile id is already saved
- THEN the audit holds one Allow row from the first import
- AND the audit holds one Deny row from the second import

### Requirement: Wide test directory
WHEN the owner-directory test makes a wide folder, THE SYSTEM SHALL set mode 0755 on that folder.

#### Scenario: Mode 0755
- WHEN the wide folder is mode 0755
- THEN `Demo::start_at` returns `the owner directory was not accepted`

## MODIFIED Requirements

## REMOVED Requirements
