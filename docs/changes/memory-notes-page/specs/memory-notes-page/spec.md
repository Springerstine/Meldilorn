# Spec Delta: memory-notes-page

## Purpose

The page lets the owner view, export, and delete stored memory for one saved profile.

## ADDED Requirements

### Requirement: Page offers stored-note actions
WHEN the owner opens the profile editor, THE SYSTEM SHALL offer Show notes, Export notes, and Delete notes. THE SYSTEM SHALL show the help `These notes stay with this profile until you delete them.`

#### Scenario: Note labels
- WHEN the page source is read
- THEN it contains Show notes, Export notes, and Delete notes
- AND it contains the help `These notes stay with this profile until you delete them.`

### Requirement: View stored notes
WHEN the owner lists stored notes for a saved profile, THE SYSTEM SHALL return the durable notes for that profile. WHEN no durable note is stored, THE SYSTEM SHALL return `{"notes":[]}`.

#### Scenario: One stored note
- WHEN a profile stores one long-term note `kept-note`
- THEN the list returns that note text
- AND a session note does not appear in the list

### Requirement: Export stored notes
WHEN the owner exports stored notes for a saved profile, THE SYSTEM SHALL return the same JSON text as the list.

#### Scenario: Export matches the list
- WHEN a profile stores one long-term note
- THEN the export text equals the list text

### Requirement: Delete stored notes
WHEN the owner deletes stored notes for a saved profile, THE SYSTEM SHALL remove the durable notes AND SHALL keep the stored memory mode.

#### Scenario: Delete then empty
- WHEN a profile stores one long-term note
- AND the owner deletes the stored notes
- THEN the list returns `{"notes":[]}`
- AND the memory mode stays `long-term`

### Requirement: Missing profile
WHEN the owner lists, exports, or deletes stored notes for an id that is not saved, THE SYSTEM SHALL refuse the command.

#### Scenario: Unknown id
- WHEN the owner lists stored notes for an id that is not saved
- THEN the error is `the profile was not found`

### Requirement: Page keys
WHEN the page calls `list_memory`, `export_memory`, and `delete_memory`, THE SYSTEM SHALL send `id`.

#### Scenario: CamelCase keys
- WHEN the bind file is read
- THEN it contains `list_memory`, `export_memory`, and `delete_memory`
- AND it contains `"id"`

## MODIFIED Requirements

### Requirement: Share needs one other profile
WHEN the owner starts a share AND the receiver id equals the source id, THE SYSTEM SHALL refuse the start AND SHALL leave sharing off.

#### Scenario: Self-share
- WHEN the owner starts a share from `home` to `home` with confirm `yes`
- THEN the error is `a profile cannot share with itself`
- AND the share state stays `none`

### Requirement: End with no copy
WHEN a share is pending AND the owner chooses "End with no copy", THE SYSTEM SHALL end the share.

#### Scenario: End with no copy
- WHEN a live share is turned off
- AND the owner chooses "End with no copy"
- THEN the share state is `none`

## REMOVED Requirements
