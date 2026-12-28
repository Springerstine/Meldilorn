# Design: Memory mode on the page

The core owns `MemoryStore`. The shell opens that store. The page does not open a file.

The page keys are `id` and `mode`. The mode strings are exactly `none`, `session`, and `long-term`. The labels are None, Session, and Long-term. Any other mode is refused. The error does not echo the mode text from a path.

WHEN the owner saves a memory mode for a saved profile, THE SYSTEM SHALL store that mode. WHEN the owner reads the mode, THE SYSTEM SHALL return the stored string. A missing mode returns an empty string.

A set save choice with no outside edit is refused. The error is `a save choice needs an outside edit`. The store does not fall through to a normal save. Keep mine still recovers a committed foreign lock. That recovery writes an empty lock.

Save as copy writes the pins of the source profile onto the new id.

Keep mine and Keep theirs map `the profile lock is not allowed` to `The profile lock is not allowed.`

A memory mode write records one Allow row before the store write. A failed write records one Deny row. The row stores no secret and no note bytes.

Memory mode commands use the read rule. A legacy id that still lists, loads, and runs can read and save a mode. Copy and import create a new id with no stored memory mode. The page shows Session for that missing mode. Rollback does not change the memory mode.

This slice does not add an ADR. ADR-0012 stays ACCEPTED.
