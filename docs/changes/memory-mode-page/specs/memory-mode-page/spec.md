# Spec Delta: memory-mode-page

## Purpose

The page lets the owner choose none, session, or long-term memory for one saved profile.

## ADDED Requirements

### Requirement: Page offers the three memory modes
WHEN the owner opens the profile editor, THE SYSTEM SHALL offer the labels None, Session, and Long-term.

#### Scenario: Three labels
- WHEN the page source is read
- THEN it contains None, Session, and Long-term
- AND it contains the help `This chooses what the profile remembers.`

### Requirement: Save a memory mode
WHEN the owner saves `none`, `session`, or `long-term` for a saved profile, THE SYSTEM SHALL store that mode.

#### Scenario: Session then long-term
- WHEN the owner saves `session` for a saved profile
- AND then saves `long-term`
- THEN the stored mode is `long-term`

### Requirement: Read a memory mode
WHEN the owner reads the memory mode of a saved profile, THE SYSTEM SHALL return the stored mode string. WHEN no mode is stored, THE SYSTEM SHALL return an empty string.

#### Scenario: Missing then stored
- WHEN a profile is saved and no mode is stored
- THEN the read returns an empty string
- AND after the owner saves `none` the read returns `none`

### Requirement: Unknown mode
WHEN the owner saves a mode that is not `none`, `session`, or `long-term`, THE SYSTEM SHALL refuse the write AND SHALL leave the stored mode unchanged.

#### Scenario: Unknown mode text
- WHEN the owner saves `session`
- AND then saves `forever`
- THEN the error is `the memory mode is not allowed`
- AND the stored mode stays `session`

### Requirement: Missing profile
WHEN the owner saves a memory mode for an id that is not saved, THE SYSTEM SHALL refuse the write.

#### Scenario: Unknown id
- WHEN the owner saves `session` for an id that is not saved
- THEN the error is `the profile was not found`

### Requirement: Page keys
WHEN the page calls `set_memory_mode` and `memory_mode`, THE SYSTEM SHALL send `id` and `mode`.

#### Scenario: CamelCase keys
- WHEN the bind file is read
- THEN it contains `set_memory_mode` and `memory_mode`
- AND it contains `"id"` and `"mode"`
- AND it does not contain `memoryMode`

## MODIFIED Requirements

### Requirement: Save choice needs an outside edit
WHEN no outside edit is present AND the owner saves with Keep mine, Keep theirs, or Save as copy, THE SYSTEM SHALL refuse the save AND SHALL leave the history unchanged. WHEN the latest version holds a foreign lock AND no outside edit is present AND the owner saves with Keep mine, THE SYSTEM SHALL write an empty lock.

#### Scenario: Choice with no outside edit
- WHEN a profile is saved
- AND the owner saves with Keep mine, Keep theirs, or Save as copy
- AND no outside edit is present
- THEN the error is `a save choice needs an outside edit`
- AND the history length stays 1

#### Scenario: Keep mine recovers a committed foreign lock
- WHEN the latest lock is `{"kept":true}`
- AND no outside edit is present
- AND a save with no choice returns a codec error
- AND the owner saves with Keep mine
- THEN the store writes `{}`

### Requirement: Save as copy keeps pins
WHEN the owner chooses Save as copy, THE SYSTEM SHALL write the pins of the source profile onto the new id.

#### Scenario: Copy keeps the source pin
- WHEN the source profile pins one module
- AND an outside edit is present
- AND the owner chooses Save as copy
- THEN the new id holds that pin
- AND the source pins stay in place

### Requirement: Lock error on a failed choice
WHEN Keep mine or Keep theirs fails because the profile lock is not allowed, THE SYSTEM SHALL show `The profile lock is not allowed.`

#### Scenario: Keep theirs and a foreign lock
- WHEN an outside edit writes a foreign lock
- AND the owner chooses Keep theirs
- THEN the shell error is `the profile lock is not allowed`
- AND the page maps that error to `The profile lock is not allowed.`

#### Scenario: Keep mine and a lock that is not allowed
- WHEN the owner chooses Keep mine
- AND the save fails because the profile lock is not allowed
- THEN the shell error is `the profile lock is not allowed`
- AND the page maps that error to `The profile lock is not allowed.`

### Requirement: Legacy memory mode
WHEN a profile id fails `saved_profile_id_ok` AND that profile still lists, loads, and runs, THE SYSTEM SHALL read and save the memory mode for that id.

#### Scenario: Legacy id keeps a mode
- WHEN a saved profile is moved to id `bad:id`
- AND the owner saves `session` for `bad:id`
- THEN the stored mode is `session`

### Requirement: Copy and import have no stored mode
WHEN copy or import creates a new profile id, THE SYSTEM SHALL leave that id with no stored memory mode. WHEN the page reads that missing mode, THE SYSTEM SHALL show Session.

#### Scenario: Copy has no mode
- WHEN the owner copies `home` to `home-copy`
- THEN the memory mode read for `home-copy` is an empty string

### Requirement: Rollback keeps the memory mode
WHEN the owner rolls back a profile, THE SYSTEM SHALL leave the stored memory mode unchanged.

#### Scenario: Rollback keeps session
- WHEN the owner saves `session`
- AND then rolls back to an earlier version
- THEN the stored mode stays `session`

### Requirement: Memory mode audit rows
WHEN a memory mode write succeeds, THE SYSTEM SHALL record one Allow row with action `memory-mode`. WHEN a memory mode write fails after that Allow row, THE SYSTEM SHALL record one Deny row with action `memory-mode`.

#### Scenario: Allow then Deny
- WHEN the owner saves `session`
- THEN the audit holds one Allow `memory-mode` row
- WHEN a later save fails after the Allow row
- THEN the audit holds one Deny `memory-mode` row

## REMOVED Requirements
