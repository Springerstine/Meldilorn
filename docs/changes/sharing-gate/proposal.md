# Proposal: Sharing gate

## Why

Turn-off needs a hidden snapshot and an owner choice. ADR-0011 is accepted. Phase 3 Q10 accepts the agent design list. Zachary approved the ASCII scope-name rule on 2026-12-11 at 11:21 CT. The approval is an owner chat decision.

## What changes

The core holds the share rules and the scope-name check. The store saves the gate bytes. The page does not take the store.

## Capabilities

- New: `sharing-gate`: R-MEM-5, R-ML2-11, R-ML2-15 through R-ML2-25.

## Appetite

One product slice. Tests use in-memory rows. No new external crate.

## No-gos

- No virtualization.
- No at-rest encryption.
- No container mount.
- No listener.
- No new external crate.
- No change to the trust envelope beyond the review carries.

## Impact

One module in `meldi-core` and one file helper in `meldi-store`. Dev Security reviews the deny rules.
