# Design: Save conflict choices on the page

The core owns the outside-edit stop and the three save choices. The shell opens the store and calls `ProfileStore::save`. The page does not open a file.

`save_profile` keeps the current keys. It adds `saveChoice` and `copyId`. An empty `saveChoice` is a normal save. The labels are exactly "Keep mine", "Keep theirs", and "Save as copy". Any other choice is refused. The error does not echo the choice text from a path.

WHEN a save meets an outside edit and `saveChoice` is empty, THE SYSTEM SHALL return `an outside edit stops this save`. The page shows `An outside edit stops this save.` The page then offers the three labels. The page does not say "merge conflict".

Keep mine writes the caller profile. Keep theirs writes the outside bytes after the codec accepts them. Save as copy writes `copyId` and leaves the original files in place. The same id is refused. An id that is already saved is refused. The new id uses the save id check.

Save still writes one Allow row before the store write. A failed write writes one Deny row.

The page sends camelCase keys. `saveChoice` and `copyId` match the Tauri 2 default.

The shell IPC test calls `diff_versions` with `fromVersion` and `toVersion`. It calls `rollback_profile` with `version`. It checks that the version list uses the `version` key.

Rollback restores the lock bytes of the chosen version. Those bytes hold the pins.

This slice does not add an ADR. Phase 3 Q23 stays a selected option (team pick). ADR-0002 stays ACCEPTED.
