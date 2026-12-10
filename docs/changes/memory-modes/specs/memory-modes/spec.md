# Spec Delta: memory-modes

## Purpose

The core stores none, session, and long-term memory for one profile. The product file is SQLite. A query without a profile id fails.

## ADDED Requirements

### Requirement: Memory mode chooses what is kept

WHEN a profile uses none, THE SYSTEM SHALL store no memory row. WHEN a profile uses session, THE SYSTEM SHALL drop that profile's session notes when the run stops AND SHALL NOT save those notes. Stop removes only the session notes for that profile id. Stop does not delete long-term rows. WHEN a profile uses long-term, THE SYSTEM SHALL return the notes on the next run.

#### Scenario: Three modes

- WHEN the owner saves one note in each mode
- THEN `memory_modes_keep_the_right_rows` passes
- AND none has no memory row
- AND session notes are absent after stop
- AND long-term notes are present on the next run

#### Scenario: Stop

- WHEN the owner stops a profile
- THEN `stop_drops_session_notes_only` passes
- AND the session notes for that profile are gone
- AND the long-term notes remain

### Requirement: A profile query stays in that profile

WHEN the owner queries profile A, THE SYSTEM SHALL NOT return a row from profile B. WHEN a query has no profile id, THE SYSTEM SHALL fail.

#### Scenario: Two profiles

- WHEN profile A and profile B each have a note
- THEN `query_stays_inside_one_profile` passes
- AND the query for A does not return the note from B
- AND a query with no profile id fails

### Requirement: Every memory row has an owner id

THE SYSTEM SHALL keep an owner id on every memory row. The core SHALL make a random 128-bit owner id at first run. The id SHALL NOT use the UUID version 4 layout. The core SHALL compare the stored id at start. A failed check SHALL fail closed.

#### Scenario: Owner id on the row

- WHEN the owner stores a memory row
- THEN `every_memory_row_has_an_owner_id` passes
- AND the row owner id is 16 bytes

#### Scenario: Check at start

- WHEN the core opens the store
- THEN `owner_id_is_checked_at_start` passes
- AND a later open reads the same id
- AND a changed id fails closed

#### Scenario: Read check

- WHEN a stored owner id does not match the owner id from start
- THEN `read_fails_when_the_owner_id_does_not_match` passes
- AND the query fails closed

### Requirement: Memory works with no network

WHEN the memory tests run, THE SYSTEM SHALL use memory with no network connection.

#### Scenario: No network

- WHEN the memory tests run
- THEN `memory_tests_run_with_no_network` passes
- AND the process opens no TCP socket

### Requirement: Keep theirs checks the directory id

WHEN the owner chooses "Keep theirs" AND the decoded profile id differs from the directory id, THE SYSTEM SHALL return Codec before any write.

#### Scenario: Different profile id

- WHEN the decoded profile id differs from the directory id
- THEN `keep_theirs_rejects_a_different_profile_id` passes
- AND the history does not change

## MODIFIED Requirements

## REMOVED Requirements
