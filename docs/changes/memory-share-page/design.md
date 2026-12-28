# Design: Memory sharing on the page

The core owns `ShareGate`. The shell opens that gate. The page does not open a file.

The page keys are `id`, `receiverId`, `scope`, `confirm`, and `choice`. Confirm is exactly `yes`. Any other confirm is refused. The error is `sharing needs a confirm`. There is no second confirm on turn-off.

The share ids must pass `saved_profile_id_ok` and the ASCII share-name rule. The scope name uses the same ASCII rule. The owner directory holds one `share-state` file. A live share or a pending choice refuses a second start.

WHEN the owner reads the share for the source profile, THE SYSTEM SHALL return `none`, `live`, or `pending`. A pending read writes the no-answer audit once when that row is missing.

Turn-off uses the four phase 3 Q9 labels. "Decide later" stays pending.

Memory mode commands use the read rule. A legacy id that still lists, loads, and runs can read and save a mode. Copy and import write a new id and do not copy the memory file. A missing mode reads as an empty string. The page shows Session for that empty string. Rollback writes profile versions. It does not change the memory mode.

A memory mode write records one Allow row before the store write. A failed write records one Deny row.

This slice does not add an ADR. ADR-0011 stays ACCEPTED.
