# Design: Sharing gate

- Status: Draft.
- Date: 2026-12-11.
- Related: ADR-0011. ADR-0021. P3-8. P3-9.

## 4. Proposed design

The gate starts denied. The owner approves a receiver before that receiver can read the live scope. Turn-off copies the source rows into an owner-only snapshot and pauses the live read. Keep hands that snapshot over, except rows deleted during Pending. Delete purges the snapshot and leaves the source rows. Cancel restores the live read. Esc and a dialog close stay pending.

A scope name matches `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. The check does not fold and it does not truncate. Free text rejects C0, DEL, C1, Unicode 16.0.0 format characters, bidi controls, U+2028, U+2029, and non-characters.

Audit rows go through `AuditPort`. A failed append fails closed and does not apply the step. The time field is a counter. The gate adds one on each row. It does not read a wall clock.

`add_receiver` stores the receiver as unapproved and writes `share-add-receiver`. That receiver cannot read until `approve`. A receiver added during Pending does not join that snapshot.

These steps write one row: approve (`share-approve`), turn-off (`share-turn-off`), add receiver (`share-add-receiver`), change scope (`share-change-scope`), Keep (`share-keep`), Delete (`share-delete`), Cancel (`share-cancel`), and No answer (`share-no-answer`). A source-profile delete writes `share-source-deleted`. A receiver delete writes `share-receiver-deleted`. A denied read writes `share-deny`. A second turn-off does not write a second row.

An invalid scope name, a tampered record, and an unreadable rule file fail closed. A text longer than 65535 bytes is rejected. The store read stops at 1 MiB.

The store writes the gate bytes. `meldi-ui` does not depend on that store.
