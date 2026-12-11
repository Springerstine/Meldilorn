# Spec Delta: simple-mode-ui

## Purpose

Simple mode shows a profile list and a profile editor. The page calls only `UiPort`.

## ADDED Requirements

### Requirement: The list and the editor have no graph

WHEN the owner opens simple mode, THE SYSTEM SHALL show the profile list and the profile editor. THE SYSTEM SHALL NOT show a graph canvas.

#### Scenario: List and editor

- WHEN the page builds the simple screen
- THEN `simple_mode_shows_the_list_and_the_editor_without_a_graph` passes
- AND the markup has a profile list
- AND the markup has a profile editor
- AND the markup has no graph

### Requirement: Each control has one sentence

WHEN a simple-mode control is shown, THE SYSTEM SHALL show a plain label and one sentence of help.

#### Scenario: Help text

- WHEN the simple screen is built
- THEN `each_control_has_one_sentence_of_help` passes
- AND each help string is one sentence

### Requirement: The page crate stays on the UI trait

WHEN the page crate is built, THE SYSTEM SHALL depend on `meldi-core` for `UiPort`. THE SYSTEM SHALL NOT depend on the model client crate or the file store crate.

#### Scenario: Dependencies

- WHEN the page crate manifest is read
- THEN `the_page_crate_does_not_pull_the_model_client_or_the_file_store` passes
- AND the manifest names `meldi-core`
- AND the manifest does not name the model client crate
- AND the manifest does not name the file store crate

## MODIFIED Requirements

## REMOVED Requirements
