# Proposal: Offline only and readiness on the page

## Why

The page shows the checkbox "Stay on this computer". That control does not save. The profile file has no `offline_only` field. R-OFF-5 and R-OFF-6 ask for a saved offline-only flag, a core block of module network access, and a readiness list before a run.

## What changes

The owner can mark a profile offline only. The save writes `offline_only` in the profile version. The page reads that saved value when the profile opens. A missing field loads as false. Copy, export, import, Keep mine, Keep theirs, and Save as copy keep the flag of the profile they write. Rollback restores the earlier version. One exception: when the current flag is true and the old flag is false or missing, the new version keeps `offline_only` true. Every other restored field stays. The lock bytes stay exact. In every other case the restored tree stays byte-equal to the old one. Only the owner turns the flag off, by clearing the checkbox and saving.

WHILE a profile is offline only, a run or a resume in the shell refuses a non-loopback model call and a tool that is not a note tool. The shell uses core functions for that check and writes one Deny audit row. `check_network_grant` is a hook for a later module network grant. The manifest has file rules only today, and `Core` does not call that hook in its approval path. A local model call to a loopback server still runs. The page lists each module that needs the network before a run.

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
