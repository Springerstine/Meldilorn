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
- THEN the run returns the pending tool and a sanitized input
- AND the note is not read

### Requirement: Pause view
WHEN a tool call pauses, THE SYSTEM SHALL show the tool and the same input that will run and SHALL omit the prompt and the note body.

#### Scenario: Shown input
- WHEN the owner sees a paused `read_note` call
- THEN the shown input is byte-for-byte the name that `read_note` will open

### Requirement: Input check
WHEN a tool call arrives, THE SYSTEM SHALL refuse it before a pause unless the tool would accept that input exactly as shown.

#### Scenario: Bad name
- WHEN `read_note` receives a name longer than 64 bytes, a control character, U+202E, a zero-width character, or a path separator
- THEN the run returns `the tool input is not allowed`
- AND no tool runs
- AND no pause is held
- AND the error does not contain the input

#### Scenario: Later pause
- WHEN a later tool call in the same loop has a bad input
- THEN the run refuses that call
- AND no new pause is held

#### Scenario: List input
- WHEN `list_notes` receives a non-empty input
- THEN the run refuses the call
- AND no pause is held

### Requirement: Approved tool
WHEN the owner approves a paused tool, THE SYSTEM SHALL run that tool and SHALL treat the tool output as data.

#### Scenario: Resume
- WHEN the owner approves the paused `read_note` call
- THEN the tool runs
- AND the next model answer is returned

### Requirement: One-use pause
WHEN a resume names a graph that is not paused, or a token that does not belong to that graph, or a token that was already used, THE SYSTEM SHALL refuse the resume and SHALL not run the tool.

#### Scenario: Replay
- WHEN the owner resumes the same pause token twice
- THEN the second resume fails
- AND the tool runs once

### Requirement: Deny stays deny
WHEN the caller policy is Deny for the paused tool, THE SYSTEM SHALL deny the resume and SHALL not turn Deny into Ask.

#### Scenario: Policy deny
- WHEN the owner approves a tool whose rule is Deny
- THEN the tool does not run

### Requirement: Cancel
WHEN the owner denies a paused tool, THE SYSTEM SHALL clear the pause and SHALL not run the tool.

#### Scenario: Deny
- WHEN the owner denies the paused call
- THEN a later approve finds no waiting tool

### Requirement: New run
WHEN a new profile run starts, THE SYSTEM SHALL clear any held pause.

#### Scenario: Later run
- WHEN a pause is waiting and a new run finishes
- THEN approve finds no waiting tool

### Requirement: Setup error
WHEN resume cannot open the endpoint, the profile, the client, or the audit file, THE SYSTEM SHALL keep the held pause.

#### Scenario: Bad endpoint
- WHEN resume uses a port that is not allowed
- THEN the pause stays
- AND a later approve can finish the loop

### Requirement: Tool list
WHEN the model asks for a tool that is not in the loop list, THE SYSTEM SHALL deny the call and SHALL not run the tool.

#### Scenario: Outside tool
- WHEN the loop list is `read_note` and the model asks for `list_notes`
- THEN the run fails closed
- AND the tool does not run

### Requirement: Default tools
WHEN the page saves with its default tools text, THE SYSTEM SHALL accept that text and SHALL store `read_note` and `list_notes`.

#### Scenario: Default save
- WHEN the saved tools text is the shared default
- THEN the save succeeds

### Requirement: Note read
WHEN `read_note` opens a note on Unix, THE SYSTEM SHALL refuse a symlink and a non-file and SHALL read at most one byte past the tool output cap.

#### Scenario: Long note
- WHEN the note is longer than the tool output cap
- THEN the tool fails closed

### Requirement: Note list
WHEN `list_notes` reads the notes folder, THE SYSTEM SHALL omit a symlink and a directory and SHALL keep at most 32 names.

#### Scenario: Mixed folder
- WHEN the folder holds a file, a symlink, and a directory
- THEN the list names the file
- AND the list omits the symlink and the directory

### Requirement: Loop depth
WHEN a profile run sets a loop depth, THE SYSTEM SHALL fail closed before HTTP.

#### Scenario: Depth
- WHEN the saved profile has a loop depth
- THEN the run returns the unsupported message
- AND no tool runs

### Requirement: Redaction
WHEN a loop writes an audit row or an error, THE SYSTEM SHALL omit the prompt, the answer, the note text, and the tool input.

#### Scenario: Audit
- WHEN a tool call pauses or finishes
- THEN the audit file does not contain the prompt
- AND the audit file does not contain the note text
- AND the audit file does not contain the tool input
