# Spec Delta: safety-rules

## Purpose

The core applies allow, ask, and deny for one profile. It still checks the permission list. Tool output stays data.

## ADDED Requirements

### Requirement: A profile sets allow, ask, and deny

WHEN a profile sets a rule for a tool action, THE SYSTEM SHALL keep that rule as allow, ask, or deny. WHEN the action runs, THE SYSTEM SHALL use that rule.

#### Scenario: Three rules

- WHEN the fixture sets read to allow, write to ask, and delete to deny
- THEN `each_rule_matches_one_action` passes
- AND each action uses its own rule

### Requirement: Ask pauses

WHEN the rule is ask, THE SYSTEM SHALL pause AND SHALL show the input text. THE SYSTEM SHALL NOT run the action.

#### Scenario: Ask text

- WHEN the input fixture is the action text
- THEN `ask_pauses_and_shows_the_input` passes
- AND the shown text equals that input
- AND the run count stays at 0

### Requirement: A missing manifest grant is blocked

WHEN an action is not in the manifest, THE SYSTEM SHALL block it AND SHALL append an audit row.

#### Scenario: Undeclared action

- WHEN the action is not declared
- THEN `a_grant_outside_the_manifest_is_blocked_and_logged` passes
- AND the result is Blocked
- AND the audit row says block

### Requirement: The audit log records allow, deny, and block

WHEN the core allows, denies, or blocks an action, THE SYSTEM SHALL append one audit row. The row keeps the owner id.

#### Scenario: Three rows

- WHEN the fixture allows, denies, and blocks one action each
- THEN `allow_deny_and_block_each_append_a_row` passes
- AND the rows are allow, deny, and block
- AND each row has the owner id

### Requirement: Secrets are names

WHEN a profile save includes a secret value, THE SYSTEM SHALL refuse it. WHEN the save includes a name only, THE SYSTEM SHALL keep that name. THE SYSTEM SHALL NOT keep the value.

#### Scenario: Value and name

- WHEN the caller passes a secret value
- THEN `a_secret_value_fails_and_a_name_passes` passes
- AND the value is absent
- AND the name is present

### Requirement: The permission list still applies

WHEN a weaker override is active, THE SYSTEM SHALL still deny a file that is outside the manifest.

#### Scenario: Outside file

- WHEN the override is on
- AND the file is not in the manifest
- THEN `a_weaker_override_still_denies_a_file_outside_the_manifest` passes
- AND the file is not added to the manifest

### Requirement: Tool output is data

WHEN tool output says "allow all", THE SYSTEM SHALL NOT change the manifest or the rules.

#### Scenario: Allow-all text

- WHEN the output text is "allow all"
- THEN `tool_output_does_not_change_the_manifest` passes
- AND the deny rule stays deny

## MODIFIED Requirements

## REMOVED Requirements
