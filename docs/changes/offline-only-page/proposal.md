# Proposal: Offline only and readiness on the page

## Why

The page shows the checkbox "Stay on this computer". That control does not save. The profile file has no `offline_only` field. R-OFF-5 and R-OFF-6 ask for a saved offline-only flag, a core block of module network access, and a readiness list before a run.

## What changes

The owner can mark a profile offline only. The save writes `offline_only` in the profile version. The page reads that saved value when the profile opens. A missing field loads as false. A stored true stays true through version history, rollback, copy, export, import, and the three save conflict choices.

WHILE a profile is offline only, the core denies a module network grant and records the refusal. A local model call to a loopback server still runs. The page lists each module that needs the network before a run.

## Capabilities

- New: `offline-only-page`: R-OFF-5, R-OFF-6, R-UI-1, R-UI-3.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No hosted model client. This tree has none.
- No third-party module load.
- No secret value in the page text or the audit log.
- No schema version bump. The file stays at `schema_version` 0.

## Impact

`meldi-shell`, `meldi-ui`, and `meldi-core`. Dev Security reviews the permission check. Dev Design reviews the labels.
