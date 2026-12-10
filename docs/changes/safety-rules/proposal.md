# Proposal: Safety rules

## Why

A profile can be saved. It cannot set allow, ask, or deny yet. Phase 3 slice P3-4 is that rule set. The signer is a later slice.

## What changes

The core stores one rule per tool action. The names are Allow, Ask, and Deny. Ask pauses and shows the input. Ask writes one audit row. A grant outside the manifest is denied and logged. No matching rule is Deny. A secret is a name. The API has no value. A weaker override does not skip the permission list. Tool output does not change the manifest. `PolicyPort` and `AuditPort` are the ports. The in-memory lists are test adapters.

## Capabilities

- New: `safety-rules`: R-SAFE-1, R-SAFE-2, R-SAFE-3, R-SAFE-4, R-SAFE-5, R-SAFE-14, and R-TOOL-3.

## Appetite

One product slice. Tests land with the rules.

## No-gos

- Audit signing is hybrid Ed25519+ML-DSA-65 (ADR-0015). This change does not sign. No envelope.
- No phase 3 Q18 field grammars.
- No at-rest encryption and no zeroize pass.
- No new crate.
- No container mount and no listener.
- No secret value in a file or a log.

## Impact

One rule list and one audit list on the owner machine. The container tier still returns `NoHandoff`. Dev Security reviews this change because it sets the permission check.
