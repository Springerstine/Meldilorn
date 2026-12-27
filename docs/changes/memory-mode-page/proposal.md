# Proposal: Memory mode on the page

## Why

The core stores none, session, and long-term memory for one profile. The simple editor shows a Memory control. That control still shows a fixture value. After save conflict choices on the page, the owner still cannot choose the memory mode from the page. R-MEM-1, R-UI-1, and R-UI-3 ask for that work.

## What changes

The page offers None, Session, and Long-term. The owner saves one of those modes for the open profile. The page reads the stored mode when the owner opens that profile. An unknown mode is refused. A missing profile is refused.

This change also refuses a set save choice when no outside edit is present. Save as copy keeps the pins of the source profile. A failed Keep mine or Keep theirs maps `the profile lock is not allowed` to its own page text.

## Capabilities

- New: `memory-mode-page`: R-MEM-1, R-UI-1, R-UI-3.
- Modified: `save-conflict-page`: a set choice needs an outside edit. Save as copy keeps the source pins. A lock error has its own page text.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No Q22 word list.
- No sharing confirm step.
- No offline flag write. The profile file has no `offline_only` field yet.
- No secret value in the page text or the audit log.

## Impact

`meldi-shell`, `meldi-ui`, and `meldi-core`. Dev Security reviews the new memory commands. Dev Design reviews the labels.
