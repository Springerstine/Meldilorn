# Spec Delta: private-staging-copy

## Purpose

The core copies bytes from a checked source fd into a private file. The caller passes the size limit. A failed check emits no mount.

## ADDED Requirements

### Requirement: The staging directory and the staged file are owner-only

WHEN the core stages a checked fd, THE SYSTEM SHALL create the staging directory at mode `0o700` AND SHALL create the staged file at mode `0o600`. WHEN the directory or the file already exists with a looser mode, THE SYSTEM SHALL tighten that mode. WHEN the mode cannot be set, THE SYSTEM SHALL fail closed.

#### Scenario: Modes

- WHEN the core stages a regular file
- THEN `copy_uses_the_fd_and_drop_deletes_it` passes
- AND the directory mode is `0o700`
- AND the staged file mode is `0o600`

#### Scenario: Loose modes

- WHEN the staging directory mode is `0o755`
- AND a live staged file mode is `0o644`
- THEN `loose_staging_modes_are_tightened` passes
- AND the directory mode is `0o700`
- AND the staged file mode is `0o600`

### Requirement: The copy comes from the checked fd

WHEN the core stages an opened grant, THE SYSTEM SHALL read that fd from the start. WHEN the source has more than one link, THE SYSTEM SHALL fail closed. WHEN the source file changes after the copy, THE SYSTEM SHALL keep the staged bytes unchanged.

#### Scenario: Later source edit

- WHEN the source gains bytes after the copy
- THEN `source_edit_after_the_copy_is_not_in_the_staged_file` passes
- AND the staged file still holds the earlier bytes

#### Scenario: Extra source link

- WHEN the source file has more than one link
- THEN `hard_linked_source_is_refused` passes
- AND the staging directory has no file

#### Scenario: Fd offset

- WHEN the fd offset is not zero
- THEN `the_copy_starts_at_the_beginning_of_the_fd` passes
- AND the staged file holds the whole source
- AND the caller offset is restored

### Requirement: The size limit fails closed

WHEN the source is larger than the caller limit, THE SYSTEM SHALL return an error AND SHALL leave no staged file.

#### Scenario: Above the limit

- WHEN the caller limit is smaller than the source
- THEN `size_limit_deletes_the_partial_file` passes
- AND the staging directory has no file

### Requirement: Every exit deletes the staged file

WHEN the staged copy is dropped, THE SYSTEM SHALL delete that file. WHEN a check fails after the file is created, THE SYSTEM SHALL delete that file.

#### Scenario: Drop

- WHEN the owner drops the staged copy
- THEN `copy_uses_the_fd_and_drop_deletes_it` passes
- AND the staged path is gone

### Requirement: Startup removes stale staged files

WHEN the core sweeps the staging directory, THE SYSTEM SHALL delete a regular file that has one link. WHEN an entry is a symlink, a directory, or a file with more than one link, THE SYSTEM SHALL fail closed AND SHALL delete nothing.

#### Scenario: Sweep error

- WHEN the staging path is a symlink
- THEN `sweep_error_stops_startup` passes
- AND the printed reason has no path
- AND startup stops

#### Scenario: Stale file

- WHEN a regular file is left in the staging directory
- THEN `startup_sweep_deletes_a_stale_file` passes
- AND that file is gone
- AND the directory mode is `0o700`

#### Scenario: Live copies

- WHEN two staged copies are still held
- AND a later stage call runs
- AND the startup sweep runs
- THEN `two_live_copies_survive_a_stage_call_and_the_sweep` passes
- AND both live files remain
- AND a stale file is gone

#### Scenario: Staging directory symlink

- WHEN the staging directory is a symlink
- THEN `symlinked_staging_dir_is_an_error` passes
- AND the real directory gains no file

#### Scenario: Nested directory

- WHEN the staging directory contains a directory
- THEN `directory_in_the_staging_dir_fails_the_sweep` passes
- AND the sweep deletes nothing

#### Scenario: Symlink

- WHEN the staging directory contains a symlink
- THEN `symlink_in_the_staging_dir_fails_closed` passes
- AND the symlink target is unchanged

#### Scenario: Extra link

- WHEN a staged file has more than one link
- THEN `hard_linked_staged_file_fails_the_next_sweep` passes
- AND the sweep returns an error

### Requirement: A failed check emits no mount

WHEN a staging check fails, THE SYSTEM SHALL emit no mount. WHEN a staging check passes, THE SYSTEM SHALL still emit no mount. P3-1 / PR3-3 stays open until a later slice proves the mount.

#### Scenario: Directory fd

- WHEN the source fd is a directory
- THEN `a_directory_fd_fails_and_writes_no_file` passes
- AND the staging directory has no file

#### Scenario: Passed copy

- WHEN the copy succeeds
- THEN `a_staged_copy_does_not_emit_a_mount` passes
- AND container binding still returns `NoHandoff`

## MODIFIED Requirements

## REMOVED Requirements
