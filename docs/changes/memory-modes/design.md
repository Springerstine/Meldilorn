# Design: Memory modes

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: ADR-0012, R-MEM-1, R-MEM-3, R-AUTH-2, R-OFF-1, R-PROF-1. `docs/design/data-and-memory.md` section 6.

## 4. Proposed design

### 4.1 Diagrams

```mermaid
flowchart TD
  PUT["Put a note"] --> MODE{"Memory mode"}
  MODE -->|None| DROP["Store no row"]
  MODE -->|Session| RAM["Keep the note for this run"]
  MODE -->|Long-term| FILE["Write one SQLite file for this profile"]
```

### 4.2 Components and responsibilities

`meldi-core` owns `MemoryStore`. The store holds `MemoryPort`. `open` builds the SQLite adapter. The product adapter is SQLite (https://www.sqlite.org/). The crate is `rusqlite` 0.44.0 with the bundled library. The workspace had no SQLite crate. One file is `memory/<profile id>/memory.sqlite`.

A fake port backs tests. `open` does not use it.

### 4.3 Interfaces and contracts

`set_mode` records none, session, or long-term. `put` follows that mode. None writes no memory row. Session keeps the note in the process. Stop removes that profile's session notes from the open run. Stop does not delete long-term rows. The session note is not in the SQLite file. Long-term writes a row. A new open returns that row.

`query` requires a profile id. A missing id fails. The query reads only that profile file.

Every row stores the owner id. The core makes 16 random bytes at first run. It reads `/dev/urandom`. It does not set UUID version 4 bits. It writes the same bytes in `config/owner-id` and `meta/owner-id`. The next open compares those files. A mismatch fails closed. A profile file with a different owner id fails the read.

Keep theirs decodes the outside profile. When the decoded profile id differs from the directory id, the store returns Codec. It does not write.

### 4.4 Data and state

A memory row has a profile id, an owner id, the scope name `note`, and the note bytes. Session rows live in the process only. Long-term rows live in that profile's SQLite file.

Data at rest is plaintext. A later slice adds AES-256-GCM or ChaCha20-Poly1305 for data at rest. SQLCipher's AES-256-CBC is not that rule. Stop overwrites session note bytes with zeros before it drops them.

### 4.5 Error handling

`MemoryError` carries no path and no note text. `MemoryStore` does not implement `Debug`.

### 4.6 Security and privacy

This slice adds no endpoint, no listener, and no crypto. It does not open a socket. It does not spawn a process. Container binding stays `NoHandoff`. `libc` is not a direct dependency.

This slice does not implement crypto. A later TLS path that we control negotiates `X25519MLKEM768` (IANA `0x11EC`) and TLS 1.3 only, with no silent classical fallback. Clients offer `X25519MLKEM768` first. `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. Signing stays hybrid Ed25519 plus ML-DSA-65. Symmetric crypto stays AES-256-GCM or ChaCha20-Poly1305.

## 5. Alternatives considered

### One SQLite file for the install

Plain summary: every profile row shares one database.

- Pros: one file to copy.
- Cons: ADR-0012 rejects that shape. A bad filter can read another profile.
- Why not: the pick is one file per profile.

### Save session notes

Plain summary: write session notes, then delete them at stop.

- Pros: one write path.
- Cons: phase 3 Q24 says session notes are not saved.
- Why not: the notes stay in the process until stop.

## 6. Testing and acceptance

| Criterion | Test |
|---|---|
| Three modes | `memory_modes_keep_the_right_rows` |
| Stop drops session notes only | `stop_drops_session_notes_only` |
| SQLite adapter file | `sqlite_adapter_keeps_one_file` |
| Profile isolation | `query_stays_inside_one_profile` |
| Owner id on the row | `every_memory_row_has_an_owner_id` |
| Owner id at start | `owner_id_is_checked_at_start` |
| Read check | `read_fails_when_the_owner_id_does_not_match` |
| No network | `memory_tests_run_with_no_network` |
| Keep theirs profile id | `keep_theirs_rejects_a_different_profile_id` |

## 7. Rollout

The caller passes the store root. This slice does not choose a home path.

## 8. Risks and open questions

- Share, export, and delete stay out of this slice.
- The scope-name length rule stays out of this slice. The allow-list is still open.
- Embedding candidates stay out of this slice.

## 9. Architecture lesson

Put the memory file behind the profile boundary. One profile file cannot answer a query for another profile.
