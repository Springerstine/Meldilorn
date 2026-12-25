# Spec Delta: agent-loop-run

## Purpose

A profile run can ask the local model, pause for a tool, and continue after the owner approves.

## ADDED Requirements

### Requirement: Plain answer
WHEN the model returns text that is not a tool call, THE SYSTEM SHALL return that answer and SHALL not run a tool.

#### Scenario: One answer
- WHEN the model returns plain text
- THEN the run returns that text
- AND no tool runs

### Requirement: Approval pause
WHEN the model asks for a declared tool, THE SYSTEM SHALL pause and SHALL not run the tool before the owner approves.

#### Scenario: Ask
- WHEN the model asks for `read_note`
- THEN the run returns `the workflow is paused`
- AND the note is not read

### Requirement: Approved tool
WHEN the owner approves a paused tool, THE SYSTEM SHALL run that tool and SHALL treat the tool output as data.

#### Scenario: Resume
- WHEN the owner approves the paused `read_note` call
- THEN the tool runs
- AND the next model answer is returned

### Requirement: Tool list
WHEN the model asks for a tool that is not in the loop list, THE SYSTEM SHALL deny the call and SHALL not run the tool.

#### Scenario: Outside tool
- WHEN the loop list is `read_note` and the model asks for `list_notes`
- THEN the run fails closed
- AND the tool does not run

### Requirement: Loop depth
WHEN a profile run sets a loop depth, THE SYSTEM SHALL fail closed before HTTP.

#### Scenario: Depth
- WHEN the saved profile has a loop depth
- THEN the run returns the unsupported message
- AND no tool runs

### Requirement: Redaction
WHEN a loop writes an audit row or an error, THE SYSTEM SHALL omit the prompt, the answer, and the note text.

#### Scenario: Audit
- WHEN a tool call pauses or finishes
- THEN the audit file does not contain the prompt
- AND the audit file does not contain the note text
