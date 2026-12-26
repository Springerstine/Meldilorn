# Proposal: Profile export and import on the page

## Why

The core can export and import a profile. The page cannot. After starter templates, the owner still cannot move a profile off the page. R-PROF-5 asks for export and import.

## What changes

The page exports the open profile. The export text has no secret value. The page imports that text. An existing profile id is refused. The stored profile stays unchanged.

A profile load error during resume keeps the held pause. The IPC test sets the owner directory to mode 0700. A snake_case key fails because `templateId` is missing.

## Capabilities

- New: `profile-export-page`: R-PROF-5, R-SAFE-5.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No prompt, answer, note text, or tool input in the audit log.
- No overwrite of a saved profile.

## Impact

`meldi-shell` and `meldi-ui`. Dev Security reviews the export text and the new commands.
