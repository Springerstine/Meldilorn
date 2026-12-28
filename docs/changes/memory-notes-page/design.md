# Design: View, export, and delete stored memory

The core owns `MemoryStore`. The shell opens that store. The page does not open a file.

The page keys are `id` only. The commands are `list_memory`, `export_memory`, and `delete_memory`.

Stored notes are the durable rows for that profile. Session notes stay in the process and are not stored. View and export read the durable rows. They do not read the hidden share snapshot.

WHEN the owner lists or exports stored notes, THE SYSTEM SHALL return JSON with a `notes` array. Each item has `scope` and `text`. An empty store returns `{"notes":[]}`.

WHEN a stored note is not UTF-8, THE SYSTEM SHALL refuse the read. The error is `the stored notes were not read`.

WHEN the owner deletes stored notes, THE SYSTEM SHALL remove the durable rows AND SHALL keep the memory mode.

Memory note commands use the read rule. A legacy id that still lists, loads, and runs can view, export, and delete stored notes.

A successful view, export, or delete records one Allow row. A failed write or read after that Allow row records one Deny row. The row stores no note bytes.

`start_share` refuses `receiver_id` equal to `id`. The error is `a profile cannot share with itself`.

This slice does not add an ADR. ADR-0012 stays ACCEPTED.
