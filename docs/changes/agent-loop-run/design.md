# Design: Agent loop run

The core owns the loop. It calls `LocalModelPort`. It does not open a socket. The shell owns the note files and the local client.

The profile tool list is the loop list. The budget is 4. A declared tool uses Ask. Any other tool is Deny.

`read_note` reads one flat name under the owner notes folder. `list_notes` lists those names. A symlink, a path with `..`, and a note over 4096 bytes fail closed.

The pause stays in process memory. It is not written to the audit file. A process exit drops the pause.

ADR-0004 is ACCEPTED. This slice does not add an ADR.
