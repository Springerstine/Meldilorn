# Proposal: Profile pins, export, and starters

## Why

A profile must pin its modules. Export must leave secrets out. Import must use the local owner id. Starter templates must be plain data.

## What changes

The core pins a module by id, version, and a SHA-384 digest. Export writes strict JSON. Import rewrites the owner id and writes one audit row. Three starter templates become profiles.

## Capabilities

- New: `profile-bundle`: R-PROF-5, R-PROF-6, R-PROF-7.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP or stdio protocol code.
- No listener.
- No localhost browser UI.
- No live container spawn.
- No crypto change beyond SHA-384 for the pin digest.

## Impact

One profile module in `meldi-core`. Dev Security reviews the export rules.
