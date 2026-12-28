# Spec Delta: simple-mode-controls

## Purpose

Simple mode gains frozen contracts for the tool catalog, the policy map, the prompt and persona fields, and the local model picker. Hosted models wait for ADR-0023.

## ADDED Requirements

### Requirement: Missing prompt and persona load as empty
WHEN a profile file has no `prompt` field or no `persona` field, THE SYSTEM SHALL load the profile AND SHALL treat the missing text as empty.

#### Scenario: Old file
- WHEN the codec reads a profile with the old keys
- THEN the load succeeds
- AND `prompt` is empty
- AND `persona` is empty

### Requirement: Encoder writes prompt and persona
WHEN the codec writes a profile, THE SYSTEM SHALL write `prompt` and `persona`.

#### Scenario: Round trip
- WHEN a profile stores prompt text and persona text
- THEN a later load returns the same text

### Requirement: Missing policy loads as no stored rules
WHEN a profile file has no `policy` field, THE SYSTEM SHALL load the profile AND SHALL store no policy rules.

#### Scenario: Old file has no policy
- WHEN the codec reads a profile with no `policy` field
- THEN the load succeeds
- AND the policy map is empty

### Requirement: A missing rule never becomes Allow
WHEN a tool has no stored rule AND the tool is on the profile tool list, THE SYSTEM SHALL treat the rule as Ask. WHEN a tool has no stored rule AND the tool is not on the profile tool list, THE SYSTEM SHALL treat the rule as Deny.

#### Scenario: Declared tool stays Ask
- WHEN the profile lists `read_note` and stores no rule for that tool
- THEN `loop_rule` returns Ask

#### Scenario: Other tool stays Deny
- WHEN the profile stores no rule for `fetch_page`
- THEN `loop_rule` returns Deny

### Requirement: Policy values are allow, ask, or deny
WHEN a `policy` value is not `allow`, `ask`, or `deny`, THE SYSTEM SHALL refuse the profile file.

#### Scenario: Bad rule text
- WHEN `policy.read_note` is `yes`
- THEN the codec refuses the file

### Requirement: Catalog shows the two built-in tools
THE SYSTEM SHALL list `read_note` and `list_notes` on the tool catalog. THE SYSTEM SHALL say that each of those tools stays on this computer. WHEN a tool name is any other name, THE SYSTEM SHALL treat that tool as a tool that needs the network.

#### Scenario: Built-in permission text
- WHEN the catalog is built for a profile
- THEN each built-in row says `This tool stays on this computer.`

### Requirement: UiPort reads the new surfaces
THE SYSTEM SHALL add read methods on `UiPort` for the tool catalog, the policy rows, the persona view, and the local model picker. Saves SHALL stay shell commands.

#### Scenario: Trait methods exist
- WHEN the page crate implements `UiPort`
- THEN the four read methods compile

### Requirement: Local picker keeps the store endpoint rule
WHEN the owner rewrites the local model endpoint, THE SYSTEM SHALL accept only `http://127.0.0.1` and ports 11434 and 8080. THE SYSTEM SHALL keep the strict `url_is_loopback` parser and the `offline_only` rules from the offline-only page.

#### Scenario: Rewrite to the other default port
- WHEN the owner file holds port 11434
- AND the rewrite asks for `http://127.0.0.1:8080`
- THEN the file holds port 8080

#### Scenario: Rewrite refuses a bad URL
- WHEN the rewrite asks for `https://127.0.0.1:11434/`
- THEN the store refuses the URL

### Requirement: Hosted models wait for an accepted ADR
WHILE ADR-0023 is not ACCEPTED, THE SYSTEM SHALL NOT add a key-store crate AND SHALL NOT add a hosted model client.

#### Scenario: Wave 0 freeze
- WHEN Wave 0 ends
- THEN the lockfiles gain no new crate

## MODIFIED Requirements

## REMOVED Requirements
