# Proposal: Save conflict choices on the page

## Why

The core stops a save when an outside edit is present. It offers "Keep mine", "Keep theirs", and "Save as copy". The page cannot send those choices. After profile versions on the page, the owner still cannot finish that save from the page. R-PROF-1, R-UI-1, and R-UI-3 ask for that work. Phase 3 Q23 is a selected option (team pick).

## What changes

When a save meets an outside edit, the page shows `An outside edit stops this save.` The page offers the three labels. Keep mine writes the profile on the page. Keep theirs writes the outside bytes. Save as copy writes a new profile and leaves the open profile in place. The page does not auto-merge.

The shell IPC test also calls `diff_versions` and `rollback_profile`. It checks `fromVersion`, `toVersion`, and the version keys. A store test checks that rollback restores the pins of the earlier version.

## Capabilities

- New: `save-conflict-page`: R-PROF-1, R-UI-1, R-UI-3.
- Modified: `profile-versions-page`: the IPC test covers diff and rollback keys. Rollback restores pins.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No Q22 word list.
- No auto-merge.
- No secret value in the page text or the audit log.

## Impact

`meldi-shell`, `meldi-ui`, and `meldi-core`. Dev Security reviews the save command change. Dev Design reviews the labels.
