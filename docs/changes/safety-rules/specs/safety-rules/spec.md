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

WHEN the rule is Ask, THE SYSTEM SHALL pause AND SHALL show the input text. THE SYSTEM SHALL NOT run the action. THE SYSTEM SHALL append one audit row. The row outcome is Ask.

#### Scenario: Ask text

- WHEN the input fixture is the action text
- THEN `ask_pauses_and_shows_the_input` passes
- AND the shown text equals that input
- AND the run count stays at 0
- AND `ask_writes_exactly_one_audit_row` passes
- AND that row outcome is Ask

### Requirement: A missing manifest grant is blocked

WHEN an action is not in the manifest, THE SYSTEM SHALL block it AND SHALL append an audit row.

#### Scenario: Undeclared action

- WHEN the action is not declared
- THEN `a_grant_outside_the_manifest_is_blocked_and_logged` passes
- AND the result is Blocked
- AND the audit row says Deny

### Requirement: The audit log records Allow, Ask, and Deny

WHEN the core decides Allow, Ask, or Deny, THE SYSTEM SHALL append one audit row. The row keeps the owner id. The outcome name is Allow, Ask, or Deny.

#### Scenario: Three rows

- WHEN the fixture decides Allow, Ask, and Deny
- THEN `allow_ask_and_deny_each_append_a_row` passes
- AND the rows are Allow, Ask, and Deny
- AND each row has the owner id

### Requirement: No matching rule is Deny

WHEN a declared action has no rule, THE SYSTEM SHALL decide Deny AND SHALL append one audit row.

#### Scenario: Missing rule

- WHEN the action is declared
- AND the policy has no rule for it
- THEN `no_matching_rule_denies_and_logs` passes
- AND the decision is Deny
- AND the audit row says Deny

### Requirement: Secrets are names

WHEN the caller saves a secret, THE SYSTEM SHALL keep the name. THE SYSTEM SHALL NOT take a secret value. `SecretRef` has no value variant.

#### Scenario: Name only

- WHEN the caller saves the name `API_TOKEN`
- THEN `a_secret_name_is_stored` passes
- AND the name is present
- AND a use of `SecretRef::Value` does not compile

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
