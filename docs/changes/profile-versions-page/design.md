# Design: Profile versions on the page

The core owns copy, history, plain diff, and rollback. The shell opens the store and calls those functions. The page does not open a file.

`list_versions` returns the version id, the timestamp, and the note. The list has no profile bytes and no lock bytes. `diff_versions` returns the tool names that differ. The text is not a raw patch. This slice does not write the phase 3 Q22 word list.

`copy_profile` writes a new profile id and one version. Copy keeps the pins. The same id is refused. An id that is already saved is refused. The new id uses the save id check. A refused id returns `the profile id is not allowed`. The error does not echo the id.

`rollback_profile` restores an earlier version as a new version. Later versions stay. An outside edit stops the rollback. The error is `an outside edit stops this save`.

Copy and rollback write one Allow row before the store write. A failed write writes one Deny row. The labels are `profile-copy` and `profile-rollback`. The row has no profile text.

The page sends camelCase keys. `fromId`, `toId`, `fromVersion`, and `toVersion` match the Tauri 2 default.

WHEN a run or a resume returns `the profile lock is not allowed`, THE SYSTEM SHALL show `The profile lock is not allowed.` The page does not say that the model did not answer.

WHEN a pin is exported and imported, THE SYSTEM SHALL keep the SHA-384 digest. The digest equals the digest of the module bytes. A check of those bytes against the imported pin passes.

This slice does not add an ADR. ADR-0002 stays ACCEPTED.
