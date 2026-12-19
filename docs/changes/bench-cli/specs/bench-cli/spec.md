# Spec Delta: bench command

## Purpose

Run the 16 GiB CPU-only benchmark from a command. Keep prompt text and answer text out of the summary.

## ADDED Requirements

### Requirement: command (R-CLI-1)

WHEN the operator runs `meldi-bench` with a candidate id, a loopback URL, and a pid or a status path THE SYSTEM SHALL print one redacted summary.

#### Scenario: redacted line

- WHEN the command finishes
- THEN the summary omits the prompt and the answer

### Requirement: clock and status file (R-CLI-2)

WHEN the command runs warm-up passes and then repeat passes THE SYSTEM SHALL time only the repeat passes and THEN read `VmHWM`.

#### Scenario: cap

- WHEN the status file is larger than 64 KiB or is a symlink
- THEN the read is refused

### Requirement: zero RSS (R-CLI-3)

WHEN peak RSS is 0 bytes THE SYSTEM SHALL fail closed.

#### Scenario: zero

- WHEN the status line is `VmHWM: 0 kB`
- THEN the gate returns an error

### Requirement: typed tool calls (R-CLI-4)

WHEN an answer matches the tool schema THE SYSTEM SHALL accept a string, a JSON number, or a boolean as the schema names it.

#### Scenario: number and boolean

- WHEN a number field is a JSON number and a boolean field is true or false
- THEN that case passes
- WHEN those fields are strings
- THEN that case does not pass

## MODIFIED Requirements

### Requirement: selected depth (R-UI-1)

WHEN the user selects a saved profile row THE SYSTEM SHALL show that row's saved loop depth.

#### Scenario: some and none

- WHEN the saved depth is 4
- THEN the field is `4`
- WHEN the saved depth is empty
- THEN the field is empty

## REMOVED Requirements
