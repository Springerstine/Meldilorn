# Proposal: Safety rules

## Why

A profile can be saved. It cannot set allow, ask, or deny yet. Phase 3 slice P3-4 is that rule set. The signer is a later slice.

## What changes

The core stores one rule per tool action. The rule is allow, ask, or deny. Ask pauses and shows the input. A grant outside the manifest is blocked and logged. Allow, deny, and block each add an audit row. A secret value is refused. A secret name is kept. A weaker override does not skip the permission list. Tool output does not change the manifest.

## Capabilities

- New: `safety-rules`: R-SAFE-1, R-SAFE-2, R-SAFE-3, R-SAFE-4, R-SAFE-5, R-SAFE-14, and R-TOOL-3.

## Appetite

One product slice. Tests land with the rules.

## No-gos

- No signing and no envelope.
- No phase 3 Q18 field grammars.
- No at-rest encryption and no zeroize pass.
- No new crate.
- No container mount and no listener.
- No secret value in a file or a log.

## Impact

One rule list and one audit list on the owner machine. The container tier still returns `NoHandoff`. Dev Security reviews this change because it sets the permission check.
