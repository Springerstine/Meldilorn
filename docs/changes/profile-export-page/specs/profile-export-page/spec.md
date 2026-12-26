# Spec Delta: profile-export-page

## Purpose

The page exports and imports one profile.

## ADDED Requirements

### Requirement: Export
WHEN the owner exports the open profile, THE SYSTEM SHALL return the profile text and SHALL omit secret values.

#### Scenario: Export home
- WHEN the owner exports `home`
- THEN the text contains the profile id
- AND the text does not contain a prompt

### Requirement: Import
WHEN the owner imports a checked profile text, THE SYSTEM SHALL save that profile.

#### Scenario: Import into an empty store
- WHEN the owner imports an exported profile into a store that does not have that id
- THEN the profile list contains that id

### Requirement: Pins and secret names
WHEN an imported bundle has a module pin or a secret name, THE SYSTEM SHALL refuse the import, SHALL save nothing, and SHALL write a Deny audit row.

#### Scenario: Pin
- WHEN the bundle holds a module pin
- THEN the error is `the profile carries pins or secret names`
- AND the profile list does not contain that id
- AND the error does not contain the pin

#### Scenario: Secret name
- WHEN the bundle holds a secret name
- THEN the error is `the profile carries pins or secret names`
- AND the profile list does not contain that id
- AND the error does not contain the secret name

### Requirement: Imported run
WHEN an imported profile has a model and `read_note`, THE SYSTEM SHALL run, pause, and finish after approval.

#### Scenario: Import then approve
- WHEN the owner imports a profile, runs it, and approves `read_note`
- THEN the loop finishes

### Requirement: Page-saved id
WHEN a saved profile id is one path segment, THE SYSTEM SHALL export and import that profile.

#### Scenario: Home
- WHEN the owner saves the id `Home` and exports it
- THEN the export contains `Home`
- AND a later import saves that id

### Requirement: Broken profile lookup
WHEN an existing profile cannot be read, THE SYSTEM SHALL refuse the import and SHALL leave the stored profile unchanged.

#### Scenario: Missing version metadata
- WHEN `version.json` is missing and the owner imports that id
- THEN the error is `the profile was not read`
- AND the stored profile bytes stay the same

### Requirement: Store open failure
WHEN the profile store cannot open during import, THE SYSTEM SHALL write a Deny audit row.

#### Scenario: Profiles path is a file
- WHEN `profiles` is a file
- THEN the error is `the profile store did not open`
- AND the audit holds a Deny row

### Requirement: Existing profile
WHEN the imported profile id already exists, THE SYSTEM SHALL refuse the import and SHALL leave the stored profile unchanged.

#### Scenario: Second import
- WHEN the same text is imported again
- THEN the error is `the profile is already saved`
- AND the error does not contain the id

### Requirement: Profile load on resume
WHEN resume cannot load the profile, THE SYSTEM SHALL keep the held pause.

#### Scenario: Profile store missing
- WHEN a tool is waiting and the profile store cannot open
- THEN resume returns `the profile was not found`
- AND a later approve can finish the loop

### Requirement: IPC owner directory
WHEN the IPC test starts the demo, THE SYSTEM SHALL use an owner directory of mode 0700.

#### Scenario: Wide directory
- WHEN `Demo::start_at` receives a directory that is not mode 0700
- THEN the error is `the owner directory was not accepted`
