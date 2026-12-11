# Spec Delta: workflow-diff

## Purpose

The page shows a workflow graph and only the visible diff rows.

## ADDED Requirements

### Requirement: The graph is a list of steps

WHEN the owner builds a workflow, THE SYSTEM SHALL keep steps, edges, and one current step.

#### Scenario: Graph

- WHEN a step and an agent loop are added
- THEN `a_graph_holds_a_step_and_an_agent_loop` passes

### Requirement: An agent loop stays inside its list and its budget

WHEN an agent loop calls a tool, THE SYSTEM SHALL deny a tool outside the list and a call past the budget.

#### Scenario: Limits

- WHEN the tool is outside the list or the budget is spent
- THEN `an_agent_loop_rejects_an_outside_tool_and_a_spent_budget` passes

### Requirement: Pause and stop are visible

WHEN a workflow runs, THE SYSTEM SHALL show the current step and SHALL pause or stop it.

#### Scenario: Controls

- WHEN pause or stop is used
- THEN `pause_and_stop_are_visible` passes

### Requirement: The diff shows only the visible rows

WHEN the diff fixture is larger than 2000 rows, THE SYSTEM SHALL copy only the window.

#### Scenario: Window

- WHEN the fixture has 2001 rows and the window is 24
- THEN `the_diff_window_copies_only_visible_rows` passes
- AND `advanced_mode_renders_a_graph_and_only_the_visible_diff_rows` passes

## MODIFIED Requirements

## REMOVED Requirements
