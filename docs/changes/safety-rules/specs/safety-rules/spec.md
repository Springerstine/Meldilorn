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
- AND the result is NotDeclared
- AND the audit row says Deny

### Requirement: The audit log records Allow, Ask, and Deny

WHEN the core decides Allow, Ask, or Deny, THE SYSTEM SHALL append one audit row. The row keeps the owner id. The outcome name is Allow, Ask, or Deny.

#### Scenario: Three rows

- WHEN the fixture decides Allow, Ask, and Deny
- THEN `allow_ask_and_deny_each_append_a_row` passes
- AND the rows are Allow, Ask, and Deny
- AND each row has the owner id

WHEN `AuditPort::append` fails, THE SYSTEM SHALL return `Err` before Allow, Ask, or Deny.

#### Scenario: Failed append

- WHEN the audit adapter fails
- THEN `a_failed_append_returns_err_before_allow_ask_or_deny` passes
- AND the run count stays at 0

WHEN the core stores a label, THE SYSTEM SHALL keep at most 256 bytes. THE SYSTEM SHALL reject `char::is_control`, U+202A through U+202E, U+2066 through U+2069, U+200B, U+0085, U+2028, and U+2029. THE SYSTEM SHALL also reject every Unicode format character (General Category Cf) in Unicode 16.0.0 (https://www.unicode.org/Public/16.0.0/ucd/extracted/DerivedGeneralCategory.txt). WHEN the label fails that filter, THE SYSTEM SHALL still write one Deny row. The stored label SHALL be `rejected-label`. WHEN that append fails, THE SYSTEM SHALL return `AuditFailed`. WHEN `SafetyProfile::new` receives an owner id, THE SYSTEM SHALL use the same filter and the same length cap. WHEN `declare` receives a bad label, THE SYSTEM SHALL reject it. THE SYSTEM SHALL NOT store that label.

#### Scenario: Short label

- WHEN the label is 256 bytes
- THEN `a_label_stores_256_bytes_and_rejects_hidden_characters` passes
- AND a hidden character is rejected
- WHEN the label is longer than 256 bytes
- THEN `a_long_label_still_writes_a_deny_row` passes
- AND the row says Deny
- AND the stored label is `rejected-label`
- WHEN the label has a control character
- THEN `a_control_label_still_writes_a_deny_row` passes
- AND the row says Deny
- AND the stored label is `rejected-label`
- WHEN the label is a Unicode format character
- THEN `a_label_stores_256_bytes_and_rejects_hidden_characters` passes
- WHEN the owner id fails the filter or is longer than 256 bytes
- THEN `owner_id_uses_the_label_filter_and_the_length_cap` passes
- WHEN `declare` receives a bad label
- THEN `a_bad_label_never_becomes_a_stored_rule` passes
- AND the label is not stored
- WHEN the placeholder append fails
- THEN `a_failed_placeholder_append_is_audit_failed` passes
- AND the result is `AuditFailed`
- AND the run count stays at 0

### Requirement: No matching rule is Deny

WHEN a declared action has no rule, THE SYSTEM SHALL decide Deny AND SHALL append one audit row.

#### Scenario: Missing rule

- WHEN the action is declared
- AND the policy has no rule for it
- THEN `no_matching_rule_denies_and_logs` passes
- AND the decision is Deny
- AND the audit row says Deny

### Requirement: Secrets are names

WHEN the caller saves a secret, THE SYSTEM SHALL keep a `SecretName`. SecretName holds names only. THE SYSTEM SHALL reject a string that is not `[A-Za-z0-9_.-]{1,64}`.

#### Scenario: Name only

- WHEN the caller saves the name `API_TOKEN`
- THEN `a_secret_name_is_stored_and_a_value_is_rejected` passes
- AND the name is present
- AND `s3cret=value` is rejected

### Requirement: The permission list still applies

WHEN a weaker override is active, THE SYSTEM SHALL still deny a file that is outside the manifest.

#### Scenario: Outside file

- WHEN the override is on
- AND the file is not in the manifest
- THEN `a_weaker_override_still_denies_a_file_outside_the_manifest` passes
- AND the file is not added to the manifest

### Requirement: Tool output is data

WHEN tool output says "allow all", THE SYSTEM SHALL NOT change a Deny rule. WHEN an action is not declared, THE SYSTEM SHALL return NotDeclared even if the rule is Allow.

#### Scenario: Allow-all text

- WHEN the output text is "allow all"
- AND the rule is Deny
- THEN `deny_wins_over_allow_all_text` passes
- AND the decision is Deny
- WHEN the action is not declared
- AND the rule is Allow
- THEN `an_undeclared_allow_is_not_declared` passes
- AND the result is NotDeclared

## MODIFIED Requirements

## REMOVED Requirements
