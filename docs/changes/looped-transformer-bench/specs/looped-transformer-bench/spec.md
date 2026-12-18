# Spec Delta: looped-transformer benchmark

## Purpose

Record a 16 GB CPU-only looped-transformer run. Keep prompt text, answer text, and secrets out of the record.

## ADDED Requirements

### Requirement: peak RSS gate (R-BENCH-1)

WHEN a benchmark run reports peak RSS above `16 * 1024 * 1024 * 1024` bytes THE SYSTEM SHALL reject the run and SHALL not call the model port.

#### Scenario: gate pass

- WHEN peak RSS is at most 16 GiB and the tool suite passes and the loop status is runtime-default
- THEN the summary sets gate_pass

#### Scenario: gate fail above 16 GiB

- WHEN peak RSS is above 16 GiB
- THEN the run returns the RSS gate error and the port call count stays zero

### Requirement: tokens per second (R-BENCH-2)

WHEN a benchmark run finishes inside the RSS gate THE SYSTEM SHALL store elapsed milliseconds, optional time to first token, and tokens per second.

#### Scenario: rate present

- WHEN elapsed milliseconds is above zero and every tool call passes
- THEN tokens_per_second is present

#### Scenario: no clock

- WHEN elapsed milliseconds is zero
- THEN tokens_per_second is empty and gate_pass is false

The token unit is PROPOSED. It counts Unicode scalar values in accepted answers. It is not a tokenizer count. This spec states no target rate.

### Requirement: tool-call validity (R-BENCH-3)

WHEN a benchmark run calls the model THE SYSTEM SHALL score a fixed tool-call suite as pass over total.

#### Scenario: invalid JSON

- WHEN an answer is not a JSON object with the expected tool name and required strings
- THEN that case does not pass and gate_pass is false

### Requirement: loop depth (R-BENCH-4)

WHEN a benchmark run sets a loop depth and the port returns loop-depth unsupported THE SYSTEM SHALL record that status and SHALL stop the suite.

#### Scenario: unsupported

- WHEN the port returns loop-depth unsupported
- THEN loop_depth_status is unsupported and later suite cases are not called

### Requirement: redacted summary (R-BENCH-5)

WHEN a benchmark summary is formatted THE SYSTEM SHALL omit prompt text, answer text, and secrets.

#### Scenario: hidden prompt

- WHEN the summary is displayed
- THEN the fixed suite prompt and the answer body are absent

## MODIFIED Requirements

### Requirement: profile list names (R-LIST-1)

WHEN the page reads a profile list THE SYSTEM SHALL parse it as JSON.

#### Scenario: special characters

- WHEN a profile name contains a comma, a brace, a quote, or a newline escape
- THEN the label shows that name

### Requirement: profile save audit (R-SAVE-1)

WHEN a profile save writes an allow audit row and the store save then fails THE SYSTEM SHALL append a deny audit row for that save.

#### Scenario: save failure after audit

- WHEN the store returns an error after the allow row
- THEN the audit log ends with a deny profile-save row and the new profile version is absent

### Requirement: unknown loop status (R-LOOP-1)

WHEN the page receives an unrecognized loop status string THE SYSTEM SHALL show Unknown.

#### Scenario: unknown text

- WHEN the status string is not runtime-default, applied, failed, or unsupported
- THEN the label is Unknown

### Requirement: clear loop depth (R-LOOP-2)

WHEN the user saves a profile or switches profiles THE SYSTEM SHALL clear the loop-depth field.

#### Scenario: clear

- WHEN a save succeeds or a profile row is chosen
- THEN the loop-depth field is empty

## REMOVED Requirements
