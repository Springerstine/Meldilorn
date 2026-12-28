# Proposal: View, export, and delete stored memory

## Why

The core stores long-term notes for one profile. The page can choose a memory mode and share a scope. The owner still cannot view, export, or delete the stored notes from the page. R-MEM-2, R-UI-1, and R-UI-3 ask for that work.

## What changes

The page offers Show notes, Export notes, and Delete notes for the open profile. Show notes lists the stored notes. Export notes shows the same notes as JSON text. Delete notes removes the stored notes and keeps the memory mode. Session notes are not stored, so they do not appear. A missing profile is refused. A note that is not UTF-8 is refused.

This change also refuses a share from a profile to itself. A test chooses "End with no copy". The duplicate wasm attribute before `share_error_text` is removed.

## Capabilities

- New: `memory-notes-page`: R-MEM-2, R-UI-1, R-UI-3.
- Modified: `memory-share-page`: a profile cannot share with itself.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No Q22 word list.
- No snapshot export. The hidden snapshot is not profile memory.
- No secret value in the page text or the audit log.
- No offline flag write.

## Impact

`meldi-shell`, `meldi-ui`, `meldi-core`, and `meldi-store`. Dev Security reviews the new memory commands. Dev Design reviews the labels.
