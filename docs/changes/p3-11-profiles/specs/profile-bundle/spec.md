# Spec Delta: profile-bundle

## Purpose

The core pins modules, exports a profile without secret values, and starts from a template.

## ADDED Requirements

### Requirement: A module pin is exact

WHEN a module is pinned, THE SYSTEM SHALL store the id, the version, and the SHA-384 digest. WHEN the bytes differ or the module is missing, THE SYSTEM SHALL fail closed.

#### Scenario: Pin

- WHEN the bytes match
- THEN `a_pin_matches_the_bytes_and_rejects_a_change` passes

### Requirement: Import rewrites the owner id

WHEN a profile is imported, THE SYSTEM SHALL set the owner id to the local 128-bit owner id AND SHALL write one audit row. WHEN the file holds a secret value or a raw key, THE SYSTEM SHALL reject it.

#### Scenario: Import

- WHEN the export names a secret and omits the value
- THEN `import_rewrites_the_owner_and_rejects_a_secret_value` passes

### Requirement: Starter templates are data

WHEN the owner picks a starter, THE SYSTEM SHALL build a valid profile. The three names are software development, research, and CAD and simulation.

#### Scenario: Templates

- WHEN each starter is used
- THEN `the_three_starters_become_valid_profiles` passes

## MODIFIED Requirements

## REMOVED Requirements
