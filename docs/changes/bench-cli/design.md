# Design: runnable benchmark command

`meldi-bench` is a binary in `meldi-local`. It calls `LocalClient`. Flags name the candidate, the loopback URL, an optional depth, warm-up, repeats, and either a pid or a status file.

Warm-up calls are not scored. `Instant` times the repeats. The status file is read after that clock. The read stops at 64 KiB. A symlink is refused. Peak RSS must be from 1 byte through 16 GiB.

The suite has five prompts. Each prompt asks for one JSON object. Fields are strings, numbers, or booleans. The validator accepts the type the schema names.

A selected profile row sets the depth field from that row. A save still clears the field.
