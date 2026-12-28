# Proposal: Memory sharing on the page

## Why

The core holds the sharing gate. The page cannot start a share, show the share, or turn sharing off. After memory mode on the page, the owner still cannot share memory from the page. R-MEM-4, R-MEM-5, R-UI-1, and R-UI-3 ask for that work. Sharing is an extra confirm step.

## What changes

The page shares one memory scope from the open profile to one other saved profile. The owner must confirm before the share starts. The page shows the share state. The owner can turn sharing off. The turn-off labels are "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later".

This change also lets a legacy profile id that still lists, loads, and runs read and save a memory mode. Copy and import create a new id with no stored memory mode. The page shows Session for that missing mode. Rollback does not change the memory mode. A memory mode write records Allow and Deny audit rows.

## Capabilities

- New: `memory-share-page`: R-MEM-4, R-MEM-5, R-UI-1, R-UI-3.
- Modified: `memory-mode-page`: a legacy id can read and save a mode. Copy, import, and rollback keep the documented memory-mode limit. Allow and Deny rows are tested.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No Q22 word list.
- No second confirm on turn-off.
- No profile-diff field for sharing. The share file is not a profile version.
- No secret value in the page text or the audit log.
- No view, export, or delete of stored notes.

## Impact

`meldi-shell`, `meldi-ui`, and `meldi-core`. Dev Security reviews the new share commands. Dev Design reviews the labels.
