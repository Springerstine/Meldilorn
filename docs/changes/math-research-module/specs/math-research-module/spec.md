# Spec Delta: math-research-module

## Purpose

Freeze the Wave 4 contracts for the math research module.

## ADDED Requirements

### Requirement: Only a Lean check can mark PROVED

WHEN the math module reports a result THE SYSTEM SHALL mark PROVED only after Lean accepts the file, the axiom list is allowed, the checked statement matches the asked statement, and the pins match the record.

#### Scenario: A sorry proof is not PROVED

- WHEN the candidate contains `sorry` or `#print axioms` shows `sorryAx`
- THEN the verdict is not PROVED

#### Scenario: A timeout is not PROVED

- WHEN the check hits the time limit
- THEN the verdict is TIMEOUT and not PROVED

### Requirement: Check time has no network

WHEN the checker runs THE SYSTEM SHALL disable network AND SHALL fail closed if a check needs a download.

#### Scenario: Network at check time fails closed

- WHEN a check starts with network enabled
- THEN the check is refused

### Requirement: Hosted math calls keep the PQ and offline gates

WHEN the math module asks for a hosted model THE SYSTEM SHALL refuse the call if the profile is offline only OR if the provider lacks `X25519MLKEM768`.

#### Scenario: Missing X25519MLKEM768 fails closed

- WHEN a hosted call negotiates a classical group
- THEN the call is refused

#### Scenario: Offline-only profile makes no hosted call

- WHEN the profile is offline only
- THEN the math module makes no hosted call

### Requirement: Published results use comparator --paranoid

WHEN the owner will publish or rely on a result THE SYSTEM SHALL require `comparator --paranoid`.

#### Scenario: Comparator missing on a relied-on result

- WHEN a relied-on result has no `comparator --paranoid` record
- THEN the result is not accepted as PROVED

## MODIFIED Requirements

## REMOVED Requirements
