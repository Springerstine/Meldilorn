# Design: Sharing gate

- Status: Draft.
- Date: 2026-12-11.
- Related: ADR-0011. ADR-0021. P3-8. P3-9.

## 4. Proposed design

The gate starts denied. The owner approves a receiver before that receiver can read the live scope. Turn-off copies the source rows into an owner-only snapshot and pauses the live read. Keep hands that snapshot over, except rows deleted during Pending. Delete purges the snapshot and leaves the source rows. Cancel restores the live read. Esc and a dialog close stay pending.

A scope name matches `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. The check does not fold and it does not truncate. Free text rejects C0, DEL, C1, Unicode 16.0.0 format characters, bidi controls, U+2028, U+2029, and non-characters.

Audit rows use fixed labels. They hold ids and a time. They do not hold snapshot text. An invalid scope name and an unreadable rule file fail closed.

The store writes the gate bytes. `meldi-ui` does not depend on that store.
