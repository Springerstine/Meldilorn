# Spec Delta: sharing-gate

## Purpose

The owner approves a share. Turn-off holds a hidden snapshot until Keep, Delete, or Cancel.

## ADDED Requirements

### Requirement: Scope names are ASCII

WHEN a scope name is stored, THE SYSTEM SHALL accept only the approved ASCII pattern and reject every other byte string.

#### Scenario: Names

- WHEN the name is valid or invalid
- THEN `scope_names_accept_the_ascii_rule_and_reject_the_rest` passes

### Requirement: The share fails closed

WHEN the owner has not approved the receiver, or the rule bytes cannot be read, THE SYSTEM SHALL deny the read.

#### Scenario: Default deny

- WHEN no approval exists
- THEN `sharing_is_denied_until_the_owner_approves` passes
- WHEN the rule bytes are not a gate record
- THEN `an_unreadable_rule_state_fails_closed` passes

### Requirement: Tests 1 to 15

WHEN the owner turns sharing off, THE SYSTEM SHALL follow ADR-0011 for tests 1 to 15.

#### Scenario: Gate

- WHEN each named test runs
- THEN `test_1_cancel_restores_the_live_read_after_restart` passes
- AND `test_2_no_answer_keeps_the_snapshot_and_writes_one_audit` passes
- AND `test_3_keep_hands_the_old_text_and_skips_later_writes` passes
- AND `test_4_delete_during_pending_and_source_profile_deleted` passes
- AND `test_5_delete_purges_the_snapshot_and_leaves_source_rows` passes
- AND `test_6_non_owner_cannot_read_or_export_or_write` passes
- AND `test_7_each_state_change_writes_one_audit_without_snapshot_text` passes
- AND `test_8_labels_and_escaped_profile_name` passes
- AND `test_9_a_second_turn_off_does_not_take_another_snapshot` passes
- AND `test_10_pending_scope_and_opt_in_do_not_change_the_snapshot` passes
- AND `test_11_one_choice_and_one_receiver_delete_leaves_the_snapshot` passes
- AND `test_12_esc_and_dialog_close_stay_pending` passes
- AND `test_13_in_flight_read_is_refused_and_the_race_has_one_terminal_row` passes
- AND `test_14_non_owner_paths_fail_closed` passes
- AND `test_15_kept_copy_survives_source_delete_and_cancel_shows_pending_writes` passes

## MODIFIED Requirements

## REMOVED Requirements
