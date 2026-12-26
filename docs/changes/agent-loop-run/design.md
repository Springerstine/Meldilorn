# Design: Agent loop run

The core owns the loop. It calls `LocalModelPort`. It does not open a socket. The shell owns the note files and the local client.

The profile tool list is the loop list. The budget is 4. A declared tool uses Ask. Any other tool is Deny. The page default tools text is `read_note, list_notes`.

A pause returns a one-use token bound to that graph. Resume needs a paused graph and that token. The caller policy stays in force. Approval turns Ask into Allow for the bound call. Deny stays Deny.

The page shows the tool and the same input that will run. The core refuses the call before a pause unless that input is already valid. `read_note` accepts one flat name: 1 to 64 bytes, ASCII letters, digits, `.`, `_`, or `-`, and no `..`. `list_notes` accepts only an empty input, because it takes no name. The pause token stores that validated string. Deny clears the pause and does not run the tool. A new run clears a held pause. Resume loads the profile and opens the audit file before it takes the held pause. A setup error on resume keeps the pause.

`read_note` uses the same name rule as the pause check. It opens one flat name under the owner notes folder. On Unix the open sets `O_NOFOLLOW` and `O_NONBLOCK`. The read stops at 4097 bytes and fails closed above 4096. On a non-Unix host the read fails closed. A new notes folder is mode 0700 on Unix. `list_notes` skips a symlink and a directory and keeps at most 32 names.

The pause stays in process memory. It is not written to the audit file. A process exit drops the pause.

ADR-0004 is ACCEPTED. This slice does not add an ADR.
