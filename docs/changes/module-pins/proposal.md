# Proposal: Module pins on the page

## Why

The core can pin a module. The page cannot. After export and import, a profile still cannot keep the module versions it uses. R-PROF-6 asks for that pin.

## What changes

The page pins one module file. The lockfile stores the id, the version, and the SHA-384 digest. Export writes those pins. Import saves them. A run checks each pin before the model call.

Save uses the same id check as export and import. A profile already on disk with an older id still lists, loads, and runs. A save of that older id is refused.

An import that the shell refuses writes one Deny `profile-import` row and no Allow row. The shell writes the Allow row before the save. A failed save then writes one Deny row.

## Capabilities

- New: `module-pins`: R-PROF-6.
- Modified: `profile-export-page`: save uses the bundle id rule. Import audit writes one row.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No module load and no sandbox adapter.
- No new listener.
- No weight pin.
- No secret value in the export or the audit log.

## Impact

`meldi-core`, `meldi-shell`, and `meldi-ui`. Dev Security reviews the pin file read and the new command.
