# Spec Delta: memory-share-page

## Purpose

The page lets the owner share one memory scope after an extra confirm step, and turn that share off.

## ADDED Requirements

### Requirement: Page offers sharing after confirm
WHEN the owner opens the profile editor, THE SYSTEM SHALL offer Share memory, Confirm share, and Stop sharing. THE SYSTEM SHALL show the help `This shares one memory scope with another profile after you confirm.`

#### Scenario: Share labels
- WHEN the page source is read
- THEN it contains Share memory, Confirm share, and Stop sharing
- AND it contains the help `This shares one memory scope with another profile after you confirm.`

### Requirement: Confirm starts a share
WHEN the owner starts a share with confirm `yes` for two saved profiles and one scope, THE SYSTEM SHALL store a live share. WHEN confirm is not `yes`, THE SYSTEM SHALL refuse the start AND SHALL leave sharing off.

#### Scenario: Confirm then live
- WHEN two profiles `home` and `notes` are saved
- AND the owner starts a share from `home` to `notes` for scope `notes` with confirm `yes`
- THEN the share state is `live`
- AND the receiver is `notes`

#### Scenario: Missing confirm
- WHEN the owner starts that share with confirm `no`
- THEN the error is `sharing needs a confirm`
- AND the share state stays `none`

### Requirement: Read the share
WHEN the owner reads the share for the source profile, THE SYSTEM SHALL return `none`, `live`, or `pending`.

#### Scenario: Missing share
- WHEN a profile is saved and no share is stored
- THEN the read returns `none`

### Requirement: Turn-off asks the four labels
WHEN the owner turns sharing off, THE SYSTEM SHALL pause the live read AND SHALL offer "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later".

#### Scenario: Turn-off then decide later
- WHEN a live share is on
- AND the owner turns sharing off
- THEN the share state is `pending`
- AND the page source contains the four labels
- WHEN the owner chooses "Decide later"
- THEN the share state stays `pending`

#### Scenario: Turn sharing back on
- WHEN the share is pending
- AND the owner chooses "Turn sharing back on"
- THEN the share state is `live`

### Requirement: Page keys
WHEN the page calls the share commands, THE SYSTEM SHALL send `id`, `receiverId`, `scope`, `confirm`, and `choice`.

#### Scenario: CamelCase keys
- WHEN the bind file is read
- THEN it contains `share_status`, `start_share`, `turn_off_share`, and `choose_share`
- AND it contains `"id"`, `"receiverId"`, `"scope"`, `"confirm"`, and `"choice"`
- AND it does not contain `receiver_id`

## MODIFIED Requirements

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
