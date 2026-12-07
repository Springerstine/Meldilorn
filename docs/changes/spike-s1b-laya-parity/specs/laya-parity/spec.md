# Spec Delta: laya-parity

## Purpose

Compare one pinned Laya checkpoint in `laya` 0.5.7 with the Rust candle runner. Keep Python out of the crate.

## ADDED Requirements

### Requirement: Locked question file

WHEN the question file names a revision other than `ad9acb9735027bc4eabc1dfb2a15d58bfec0c772`, THE SYSTEM SHALL stop and SHALL name that full id in the error.

#### Scenario: Other revision

- WHEN the question file revision is `deadbeef`
- THEN the check fails
- AND the error contains the full pinned id

### Requirement: Known question types

WHEN a question type is not `choice`, `score`, or `noul`, THE SYSTEM SHALL reject the question file.

#### Scenario: Other type

- WHEN a question type is `free-text`
- THEN the check fails
- AND the error names the type

### Requirement: Tolerance gate

WHEN the compare tool reads a rust answer and a Python answer, THE SYSTEM SHALL apply the absolute tolerance in `tolerance.json`.

#### Scenario: Inside the tolerance

- WHEN every gated absolute difference is within the tolerance
- THEN the Python parity result is pass

#### Scenario: Outside the tolerance

- WHEN a gated absolute difference is above the tolerance
- THEN the Python parity result is fail

#### Scenario: Confidence is not a gate

- WHEN the rust confidence and the Python confidence differ
- THEN the compare record names `confidence_entropy_v1`
- AND the note is `intentional difference, owner decision B`
- AND that difference does not fail the Python parity result

#### Scenario: Keys in a different order

- WHEN the choice key lists hold the same keys in a different order
- THEN each probability is compared by key
- AND the order difference is recorded
- AND the order difference does not fail the gate

### Requirement: No Python in the crate

WHEN the spike crate is built, THE SYSTEM SHALL keep `pyo3` out of the crate manifest.

#### Scenario: Manifest

- WHEN a test reads the crate manifest
- THEN the text does not name `pyo3`

## MODIFIED Requirements

None.

## REMOVED Requirements

None.
