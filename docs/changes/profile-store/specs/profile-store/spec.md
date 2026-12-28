# Spec Delta: profile-store

## Purpose

The core saves, diffs, rolls back, and copies a profile. The files are strict JSON. A port owns the codec.

## ADDED Requirements

### Requirement: Save creates a version

WHEN the owner saves a profile, THE SYSTEM SHALL create a new version with a timestamp and an optional note. The note SHALL be present only when the save sets it.

#### Scenario: Two saves

- WHEN the owner saves the same profile twice
- AND the second save sets a note
- AND the first save does not set a note
- THEN `save_twice_records_a_timestamp_and_an_optional_note` passes
- AND the history has two versions
- AND the second version has a timestamp
- AND the note is present only on the second version

### Requirement: Plain diff names the tool

THE SYSTEM SHALL show the difference between two versions in plain words. WHEN two versions differ by one tool, THE SYSTEM SHALL name that tool. The plain diff SHALL NOT be a raw patch. This slice SHALL NOT invent the phase 3 Q22 word list.

#### Scenario: One tool differs

- WHEN two saved versions differ by one tool
- THEN `plain_diff_names_the_one_tool` passes
- AND the plain diff text is that tool name

### Requirement: Rollback keeps history

WHEN the owner rolls back to an earlier version, THE SYSTEM SHALL restore that version as a new version AND SHALL keep the later version. WHEN an outside edit is present, THE SYSTEM SHALL stop the rollback AND SHALL NOT write a version. WHEN the current profile is offline only AND the chosen version has `offline_only` false or no `offline_only` field, THE SYSTEM SHALL write `offline_only` true AND SHALL keep every other restored field AND SHALL keep the lock bytes exact. In every other case the restored tree SHALL stay byte-equal to the chosen version. WHEN the current flag cannot be read, THE SYSTEM SHALL stop the rollback.

#### Scenario: Rollback

- WHEN the owner rolls back to an earlier version
- THEN `rollback_restores_the_old_tree_and_keeps_the_later_version` passes
- AND the new version tree equals the earlier tree
- AND the later version still exists

#### Scenario: Outside edit blocks rollback

- WHEN an outside edit is present
- AND the owner rolls back
- THEN `rollback_stops_when_an_outside_edit_is_present` passes
- AND the history length stays the same

### Requirement: Copy starts a new profile

THE SYSTEM SHALL copy a profile to a new profile id and a new history of one version. Copy takes no version. WHEN the copy uses the same id, THE SYSTEM SHALL refuse. WHEN the copy uses an id that is already stored, THE SYSTEM SHALL return `ProfileExists`. WHEN the id is not one path segment, THE SYSTEM SHALL return `BadId`.

#### Scenario: Copy

- WHEN the owner copies a profile to a new id
- THEN `copy_writes_a_new_id_and_one_version` passes
- AND the new id is not the source id
- AND the new history has one version
- AND a copy onto the same id is refused

### Requirement: No domain logic in the core

THE SYSTEM SHALL contain no industry-specific logic in the core. The PROPOSED template names MAY appear only under a templates path.

#### Scenario: Template names stay out of the kernel

- WHEN the kernel sources are scanned
- THEN `kernel_has_no_hard_coded_domain_name` passes
- AND the names do not appear outside a templates path

### Requirement: Outside edit stops the save

WHEN an outside edit is present, THE SYSTEM SHALL stop the save AND SHALL offer the labels "Keep mine", "Keep theirs", and "Save as copy" AND SHALL NOT auto-merge. WHEN the owner chooses "Keep mine", THE SYSTEM SHALL write the caller profile. WHEN the owner chooses "Keep theirs", THE SYSTEM SHALL decode the outside profile bytes through the port with the full profile schema (unknown keys, schema version, and profile id) AND SHALL return Codec before any write WHEN that decode fails. WHEN the decoded profile id differs from the directory id, THE SYSTEM SHALL return Codec before any write. WHEN the decode passes AND the profile id matches the directory, THE SYSTEM SHALL write the outside bytes. WHEN the owner chooses "Save as copy", THE SYSTEM SHALL write a new profile AND SHALL leave the original files in place. A save as copy onto the same id SHALL be refused. A save as copy onto an existing id SHALL return `ProfileExists`. WHEN one head file is missing, THE SYSTEM SHALL stop the save AND SHALL NOT write a version.

#### Scenario: No auto-merge

- WHEN the files change after the last version
- AND the owner saves with no choice
- THEN `outside_edit_stops_and_does_not_auto_merge` passes
- AND the history does not change
- AND the labels are "Keep mine", "Keep theirs", and "Save as copy"

#### Scenario: Keep mine

- WHEN the owner chooses "Keep mine"
- THEN `keep_mine_writes_the_caller_profile` passes
- AND the new version has the caller tools only

#### Scenario: Keep theirs

- WHEN the owner chooses "Keep theirs"
- THEN `keep_theirs_writes_the_outside_bytes` passes
- AND the new version bytes are the outside bytes

#### Scenario: Keep theirs rejects a different profile id

- WHEN the decoded profile id differs from the directory id
- AND the owner chooses "Keep theirs"
- THEN `keep_theirs_rejects_a_different_profile_id` passes
- AND the error is Codec
- AND the history does not change

#### Scenario: Save as copy

- WHEN the owner chooses "Save as copy"
- THEN `save_as_copy_leaves_the_original_profile` passes
- AND the original history stays in place
- AND the new profile has one version

#### Scenario: Save as copy id checks

- WHEN the owner saves a copy onto the same id
- AND the owner saves a copy onto an existing id
- THEN `save_as_copy_rejects_the_same_id_and_an_existing_id` passes
- AND the same id is refused
- AND the existing id returns `ProfileExists`
- AND neither history changes

#### Scenario: Partial head

- WHEN one head file is missing
- THEN `partial_head_stops_the_save` passes
- AND the history does not change

#### Scenario: Keep theirs rejects non-strict bytes

- WHEN the outside profile bytes are not strict JSON
- AND the owner chooses "Keep theirs"
- THEN `keep_theirs_rejects_non_strict_bytes` passes
- AND the error is Codec
- AND the history does not change

#### Scenario: Keep theirs rejects schema-invalid bytes

- WHEN the outside profile bytes fail the profile schema
- AND the owner chooses "Keep theirs"
- THEN `keep_theirs_rejects_schema_invalid_bytes` passes
- AND the error is Codec
- AND the history does not change

#### Scenario: Copy onto an existing id

- WHEN the owner copies onto an id that is already stored
- THEN `copy_rejects_an_existing_id` passes
- AND the error is `ProfileExists`
- AND both histories stay in place

#### Scenario: Unknown version

- WHEN the owner names a version that is not in the profile
- THEN `unknown_version_is_refused` passes
- AND the error is `UnknownVersion`
- AND the history does not change

#### Scenario: Bad id

- WHEN the id is not one path segment
- THEN `bad_id_is_refused` passes
- AND the error is `BadId`

### Requirement: Strict JSON codec

WHEN the codec reads bytes, THE SYSTEM SHALL accept strict JSON (RFC 8259, https://www.rfc-editor.org/rfc/rfc8259) AND SHALL reject bytes that are not strict JSON. The codec SHALL reject duplicate keys. The codec SHALL sit behind a port. Callers SHALL NOT parse JSON text. Schema version 0 is the only profile schema this slice writes. A key this slice does not write SHALL be rejected on a profile decode.

#### Scenario: Duplicate key

- WHEN the bytes repeat a key in one object
- THEN `codec_rejects_duplicate_keys` passes

#### Scenario: Trailing comma

- WHEN the bytes end an array or an object with a comma
- THEN `codec_rejects_a_trailing_comma` passes

#### Scenario: Comment

- WHEN the bytes contain a comment
- THEN `codec_rejects_a_comment` passes

#### Scenario: Trailing data

- WHEN bytes follow a complete JSON value
- THEN `codec_rejects_trailing_data` passes

#### Scenario: Leading zero

- WHEN a number has a leading zero
- THEN `codec_rejects_a_leading_zero` passes

#### Scenario: Unknown key

- WHEN the profile bytes contain a key this slice does not write
- THEN `codec_rejects_an_unknown_profile_key` passes

#### Scenario: Schema version

- WHEN the schema version is not 0
- THEN `codec_rejects_a_schema_version_other_than_zero` passes

#### Scenario: Round trip

- WHEN the codec encodes a profile
- THEN `codec_round_trips_a_profile` passes
- AND the decoded profile matches the encoded profile

#### Scenario: Port

- WHEN the store source is scanned
- THEN `store_encodes_through_the_codec_port` passes
- AND the store source does not name the profile JSON keys

## MODIFIED Requirements

## REMOVED Requirements
