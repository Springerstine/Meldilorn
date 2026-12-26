# Spec Delta: starter-templates

## Purpose

The simple page starts a profile from one of the three starter templates.

## ADDED Requirements

### Requirement: Starter list
WHEN the page opens, THE SYSTEM SHALL show the three starter templates with a name and one sentence of help.

#### Scenario: Three starters
- WHEN the owner opens simple mode
- THEN the page shows Software development, Research, and CAD and simulation

### Requirement: Start from a starter
WHEN the owner picks a starter, THE SYSTEM SHALL save that starter as a profile on this computer.

#### Scenario: Research
- WHEN the owner picks Research
- THEN the profile list contains Research

### Requirement: Unknown starter
WHEN the template id is not a starter, THE SYSTEM SHALL refuse the save and SHALL not echo the id.

#### Scenario: Missing id
- WHEN the shell receives an unknown template id
- THEN the error is `the template was not found`
- AND the error does not contain the id

### Requirement: Resume setup
WHEN resume cannot open the audit file, THE SYSTEM SHALL keep the held pause.

#### Scenario: Audit open fails
- WHEN a tool is waiting and the audit file cannot open
- THEN resume returns `the audit row was not written`
- AND a later approve can finish the loop
