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
- AND the Name field holds `research`
- AND the page says `Add a model and save.`

### Requirement: Starter already saved
WHEN a profile with the template id already exists, THE SYSTEM SHALL refuse the start, SHALL leave the stored profile unchanged, and SHALL not echo the id.

#### Scenario: Second click
- WHEN the owner starts Research, saves a model, and starts Research again
- THEN the error is `the starter is already saved`
- AND the model and the version stay the same
- AND the page shows that the starter is already saved

### Requirement: Unknown starter
WHEN the template id is not a starter, THE SYSTEM SHALL refuse the save and SHALL not echo the id.

#### Scenario: Missing id
- WHEN the shell receives an unknown template id
- THEN the error is `the template was not found`
- AND the error does not contain the id

### Requirement: Page argument names
WHEN the page calls `start_from_template` or `save_profile`, THE SYSTEM SHALL send the camelCase argument names that the Tauri command reads.

#### Scenario: Page keys
- WHEN the page starts a starter or saves a profile
- THEN the keys are `templateId`, `modelName`, and `loopDepth`

### Requirement: Starter run
WHEN the owner starts a starter, adds a model, and saves, THE SYSTEM SHALL run that profile.

#### Scenario: Start, save, run
- WHEN Research is started, saved with a model, and run
- THEN the model answer returns

### Requirement: Resume setup
WHEN resume cannot open the audit file, THE SYSTEM SHALL keep the held pause.

#### Scenario: Audit open fails
- WHEN a tool is waiting and the audit file cannot open
- THEN resume returns `the audit row was not written`
- AND a later approve can finish the loop
