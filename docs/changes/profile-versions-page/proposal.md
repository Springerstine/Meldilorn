# Proposal: Profile versions on the page

## Why

The core can copy a profile, list its versions, show a plain diff, and roll back. The page cannot. After module pins, the owner still cannot use those P0 profile actions from the page. R-PROF-2, R-PROF-3, and R-PROF-4 ask for that work.

## What changes

The page lists the versions of the open profile. The page shows the plain diff between two versions. The page rolls back to an earlier version and keeps the later versions. The page copies the open profile to a new id. Copy keeps the pins.

A run or a resume that meets a foreign lock shows its own page text. A pin export and import keeps the SHA-384 digest. After import, the digest matches the module bytes.

## Capabilities

- New: `profile-versions-page`: R-PROF-2, R-PROF-3, R-PROF-4.
- Modified: `module-pins`: the page maps a foreign lock. The pin round trip checks the digest.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No Q22 word list. The plain diff names the tool.
- No Keep mine control on the page.
- No secret value in the version list or the audit log.

## Impact

`meldi-shell` and `meldi-ui`. Dev Security reviews the new commands. Dev Design reviews the labels.
