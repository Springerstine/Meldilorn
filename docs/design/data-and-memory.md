# Data and Memory

- RFC ID: RFC-0007
- Owner: Dev Data. Reviewers: Dev AI Harness, Dev Security.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0002, ADR-0006, ADR-0011, ADR-0012, ADR-0017. PRD R-MEM-1 to R-MEM-5, R-AUTH-2, R-OFF-1. November Q5 and Q7. Phase 3 Q6, Q7, Q8, Q9, Q10, Q16, Q17, Q24.

## 1. Summary

Each profile owns its memory. The default is no share. The owner may opt in to named scopes. Memory works with no network. The store sits behind `MemoryPort`. ADR-0012 picks SQLite as the default adapter. One SQLite file per profile.

## 2. Context and problem

PRD R-MEM-1 lets a profile choose none, session only, or long-term. Q5 says memory is per profile unless the owner shares it. Offline use must include memory (PRD R-OFF-1). The core must keep an owner id on stored rows (R-AUTH-2).

## 3. Goals and non-goals

- Goals: separate stores by profile. A clear share path. View, export, and delete. No network for local memory.
- Non-goals: no multi-user accounts. No requirement for a hosted vector database. No measured recall target.

## 4. Proposed design

### 4.1 Modes

| Mode | What is stored | Lifetime |
|---|---|---|
| None | Nothing beyond the run record | The run record stays in the audit and profile history. It is not memory. |
| Session | Notes for the open run | The run deletes them when the run stops. Phase 3 Q24 is a selected option (team pick): "session notes are not saved". Dev Tech Lead logged the batch 1 card at 1:11 PM CST on 2026-12-05. |
| Long-term | Notes the profile can read on a later run | Until the owner deletes them. |

Phase 3 Q16 (Zachary, 2026-12-05): knowledge-base retrieval is in the first release. The PRD has no requirement id for it. This doc does not invent one. The store sits behind `MemoryPort`. The core does not ship industry documents. "First release" does not say P0 or P1. That gap stays open.

### 4.2 Port

`MemoryPort` can put, get, list, export, and delete. Every record has: profile id, owner id, scope name, and bytes. A query without a profile id fails.

Phase 3 Q7 is a selected option (team pick). It closes R-ML2-11. The core makes a random 128-bit owner id at first run. The id is stored in store metadata and in config. The core compares it at start. Every read path checks the owner id with the profile id. The paths include search, embeddings, export, and backup listing. A failed check fails closed. Import rewrites the owner id to the local id.

### 4.3 Sharing

Default queries filter to one profile (PRD R-MEM-3).

WHEN the owner opts in, the profile lists the other profile ids and the scope names (PRD R-MEM-4). The share shows in settings and in the profile diff. The audit log records it.

The turn-off instant is the moment the owner starts turn-off (PRD R-MEM-5, ADR-0011). At that instant the other profile's live read ends. The read is paused. A read that is already running ends or is refused. Each later read checks the share state. The state change is atomic. There is only one terminal answer (R-ML2-17). The system takes an owner-only hidden snapshot of the shared source. Other profiles cannot read that snapshot. The snapshot is marked at the storage layer. A non-owner path fails closed. That covers queries, export, diff, search, embedding indexes, and backups (R-ML2-20). The system does not hand over a kept copy yet.

Pending. The UI asks Keep, Delete, or Cancel. The receiving profile has no live read while the choice is pending. The source profile can write its own rows. The hidden snapshot stays in the source profile's store. Esc or a dialog close is No answer. It is not Cancel. Only an explicit Cancel control restores sharing (R-ML2-16).

During Pending, a delete also removes that row from the snapshot. An edit does not change the snapshot. A redacting edit still leaves the old text in the snapshot. Keep hands over values as of the turn-off instant, except rows the owner deleted.

**Agent design, ACCEPTED (2026-12-05, phase 3 Q10, Zachary).** The card did not ask about these rules. Zachary accepts them now. The same list is in ADR-0011 and in the PRD.

- When the source profile is deleted during Pending, the pending turn-off ends and the snapshot is purged. No kept copy is handed over. The audit state name is "source profile deleted".
- The snapshot has no time limit while Pending.
- "Honors R-MEM-2" covers delete only. An erasure delete passes through to the snapshot. The snapshot does not keep a deleted row.
- The snapshot is a temporary hold, not profile memory. The source profile can view the snapshot. No other profile can view it. The system does not export the snapshot.
- When a receiving profile is deleted during Pending, that profile leaves the share. The audit state name is "receiving profile deleted". If another receiving profile remains, the snapshot stays and the choice stays pending. If none remains, the snapshot is discarded, the pending turn-off ends, and the source profile's rows stay.
- During Pending the receiving profile cannot write the shared scope. The source profile can write its own rows.
- A second turn-off on the same scope does not take a second snapshot.
- A scope change or an opt-in change during Pending does not change the snapshot.
- The owner makes one choice per share. Keep, Delete, or Cancel applies to every receiving profile on that share.
- A receiver that opts in during Pending does not join that pending choice.

Keep. The system hands the hidden snapshot to the receiving profile. That hand-over is the static kept copy. The kept row carries the receiving profile's owner id (R-AUTH-2, R-ML2-11). The kept-copy rule does not change. The system stores the row in the receiving profile's own store. The row has no link to the live shared scope. The copy becomes that profile's own data. It stays after the share ends. The receiving profile can export it. A later delete in the source profile does not remove a copy already handed over. A source write after the turn-off instant never enters the copy. That includes a write during pending. An edit during Pending does not enter it either.

Phase 3 Q9 is a selected option (team pick). It sets the dialog labels. The labels are "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". "Decide later" is Esc or a dialog close. The outcomes stay the same. There is no second confirm. The UI renders the profile name as text, not markup (R-ML2-22). The earlier PROPOSED sentences are not the test strings. Test 8 asserts the four labels.

Delete. The system names the purge: it removes the hidden snapshot from the live store and from every index. It does not remove the source profile's rows (R-ML2-19). Bytes can remain in SQLite free pages, the WAL, and backups. This doc does not claim a secure erase (R-ML2-21). The receiving profile gets no kept copy and no derived cache, index, or embedding from that share.

Cancel. The system restores sharing from the live source. The live read returns. The system discards the hidden snapshot. The system does not make a kept copy. A write made during Pending is visible after Cancel.

No answer. The owner may leave, close the app, crash, or restart. The share stays paused and pending across restarts. The hidden snapshot stays. The system does not choose Delete. At the next open, the UI asks again. If the no-answer audit row is missing, the next open writes it. The write is idempotent by pending id. This covers a crash. Cancel and no answer are the fail-closed path.

The system writes an audit row for each state change. The fields are: owner id, time, state name, pending id, source profile id, receiving profile id, and scope name. The state name is start, Keep, Delete, Cancel, no answer, "source profile deleted", or "receiving profile deleted". The row has no snapshot bytes and no memory note text. Phase 3 Q8 is a selected option (team pick). A stored scope name is at most 128 UTF-8 bytes after NFC (Unicode Standard Annex #15, https://www.unicode.org/reports/tr15/). The system rejects a longer name. It does not truncate. The allow-list is OPEN. The bidi list is OPEN. Owner of both lists: Dev Security. This doc does not write the characters.

**Update (2026-11-29):** Zachary set the kept-copy rule at 6:29 PM CT and the snapshot time at 8:20 PM CT.

**Update (2026-11-30):** Zachary chose fail closed (9:00 AM CT). The name of this rule is "pause at start."

**Update (2026-11-30):** Dev Tech Lead (an agent) mapped "Go with best practices" to the two recommended options (ADR-0011). Own words at 12:55 PM CT: "Go with best practices". He did not name the snapshot in that reply.

### 4.4 Backend

ADR-0012 (Zachary, 2026-12-05, phase 3 Q6): SQLite is the default `MemoryPort` adapter (https://www.sqlite.org/). One SQLite file per profile. Profile files remain the truth (ADR-0002). SQLite stores memory rows. It does not replace the profile file. The earlier proposal was one SQLite file per install. That shape is not the pick.

A fake in-memory adapter is enough for kernel tests. It is not a product default.

### 4.5 Embeddings

Phase 3 Q16 puts retrieval in the first release. ADR-0017 names embedding candidates. The default candidate is `nomic-embed-text-v1.5`. The fallback name is `bge-small`. The exact Hub id for `bge-small` is not in the decision. A network-off bake-off on the owner's docs comes before a default is pinned. The store saves the model id with the vectors. This doc does not name a weight file and does not claim a dimension or a score. The hardware floor still applies (PRD R-NFR-3).

### 4.6 Retention

PROPOSED rules, not accepted:

- Session rows end with the run. Phase 3 Q24 is a selected option (team pick): "session notes are not saved". The earlier "unless saved" line is not the rule.
- Long-term rows stay until delete.
- Export writes one file per profile and includes the owner id.
- Delete removes the rows for that profile and scope. It does not delete another profile's private rows.
- On Delete, the system purges the hidden snapshot and ends the share. The source profile's own rows stay unchanged.

No default day-count is set. A number would be an invented target.

### 4.7 Privacy

Memory files are local. An offline-only profile cannot send memory to a hosted API (PRD R-OFF-5). Export is a user action. Logs do not contain secret values that happen to sit inside a memory note. PROPOSED: the export path runs the same secret-name check as profile export. That check needs a test when the store exists.

## 5. Alternatives considered

- One global memory for every profile. Q5 rejected the default. Sharing stays opt-in.
- A hosted vector service as the default. It breaks offline use (PRD R-OFF-1). A hosted store can be a later adapter. It is not the default.
- Memory inside the profile Git file. Large notes would bloat history. The profile stores the settings. The memory port stores the notes.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-MEM-1 | Three fixtures, one per mode. Session data is absent after stop. Long-term data is present on the next run. None stores no memory row. |
| R-MEM-2 | List, export, and delete a known row. After delete, get returns empty. |
| R-MEM-3 | A query for profile A does not return a row from profile B. |
| R-MEM-4 | After opt-in, a selected scope is visible to both profiles. An unselected scope is not. The diff text names the share. The audit row exists. |
| R-MEM-5 | Use the authoritative test list below. It is the only detailed list for the pending hold. |
| R-AUTH-2 | Every memory row fixture has an owner id. |
| R-OFF-1 | The memory tests run with the network blocked. |

Authoritative tests for the later sharing-code change. This list is the only detailed list:

1. Cancel restores sharing from the live source and discards the hidden snapshot. After Cancel the receiving profile can read the live scope again. Cancel after a restart does the same.
2. No answer keeps the hidden snapshot paused across a restart. The system does not choose Delete. The next open asks again. If the no-answer audit row is missing, the next open writes it once for that pending id.
3. Keep hands over snapshot values as of the turn-off instant, except rows the owner deleted. An edit during Pending does not reach the snapshot. A redacting edit still hands over the old text. Keep after a restart hands over that same snapshot. A source write after the turn-off instant does not appear in the kept copy.
4. A delete during Pending removes that row from the snapshot. Get on the snapshot store returns empty for that row. Get on the snapshot indexes returns empty for that row. Keep does not hand over the deleted row. When the source profile is deleted during Pending, the snapshot is purged and the audit state name is "source profile deleted". The delete pass-through covers R-MEM-2 delete only.
5. Delete of the share purges the snapshot and ends the share. The source rows are unchanged. The receiving profile gets no kept copy. The receiving profile also has no cache, index, or embedding left from that share.
6. A profile that is not the owner cannot read the hidden snapshot. The source profile can view it. The system does not export it. The receiving profile cannot write the shared scope during Pending.
7. Each state change writes one audit row. The fields are owner id, time, state name, pending id, source profile id, receiving profile id, and scope name. The row has no snapshot content (R-ML2-23). The scope name is at most 128 UTF-8 bytes after NFC. A longer name is rejected. It is not truncated (phase 3 Q8).
8. The test asserts the phase 3 Q9 labels. The labels are "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". There is no second confirm. The UI renders the profile name as text, not markup (R-ML2-22).
9. A second turn-off on the same scope while one is pending does not take a second snapshot.
10. A scope change or an opt-in change during Pending does not change the snapshot. A receiver that opts in during Pending does not join that pending choice.
11. Several receiving profiles lose the live read together. The owner makes one choice for the share. The confirm text is checked once for each receiving profile's name. Deleting one receiving profile leaves the snapshot in place when another receiving profile remains.
12. Esc and a dialog close leave the choice pending. The test does not treat either one as Cancel (R-ML2-16).
13. A read in flight at the turn-off instant ends or is refused. A Keep and Cancel race ends in exactly one terminal state and one audit row (R-ML2-17).
14. A non-owner cannot see the snapshot. One test covers export, diff, search, embedding indexes, and a backup listing (R-ML2-20).
15. The receiving profile can export the kept copy. A later source delete does not remove that kept copy. A write made during Pending is visible after Cancel.

## 7. Rollout and migration

The MVP includes none, session, and long-term memory (PRD R-MEM-1, P0; PRD section 7). Sharing and export are P1 (PRD R-MEM-2, R-MEM-4, R-MEM-5). A later backend change must read the old rows through `MemoryPort` and write a new adapter. It must not change profile history.

## 8. Risks and open questions

The gate files are kept off-repo, on the reviewer box only.

- ADR-0012 accepts SQLite. One file per profile. The one-file-per-install proposal is not the pick.
- Embedding candidates are in ADR-0017. No weight file is named. No size is claimed. The `bge-small` Hub id is not in the decision.
- On Delete, the system purges the hidden snapshot and ends the share. The other profile then has no kept row from that share. The source profile's own rows stay unchanged.
- R-ML2-11: A kept row must carry the receiving profile's owner id (R-AUTH-2), so that R-MEM-3 isolation applies to it. Turn-off and Keep write an audit row. Phase 3 Q7 (Zachary, 2026-12-05) says where the owner id comes from and how a read checks it. See section 4.2. The gate files stay the source of the original open point: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c. Source: Dev Security gate GATE-meldilorn-PR2-c5cd8c0.md, sha256 59f00c333b5ff659a98525988783adaf78d373a546601bf3df46abfcab9ab285.
- R-ML2-15: Keep leaves out rows the owner deleted during Pending, and the held state stays owner-only. Source: Dev Security gate GATE-meldilorn-pr2-03ce3e6.md, sha256 486235edb6c3046aa7248bee3f302f78a96e0e8ca44ef4d9b360c660af632e84.
- R-ML2-16: A dialog close or Esc counts as No answer, never as Cancel. Only an explicit Cancel control restores sharing. Source: Dev Security gate GATE-meldilorn-pr2-03ce3e6.md, sha256 486235edb6c3046aa7248bee3f302f78a96e0e8ca44ef4d9b360c660af632e84.
- R-ML2-17: A read that is running at the turn-off instant ends or is refused. Each read checks the share state. The state change is atomic, and there is only one terminal answer. Source: Dev Security gate GATE-meldilorn-pr2-03ce3e6.md, sha256 486235edb6c3046aa7248bee3f302f78a96e0e8ca44ef4d9b360c660af632e84.
- R-ML2-19: Delete names exactly what it purges and never removes source rows. A test asserts that the source rows are unchanged. Source: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c.
- R-ML2-20: Exclude the snapshot from every non-owner path (queries, export, diff, search and embedding indexes, backups). Mark it at the storage layer and fail closed. Source: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c.
- R-ML2-21: A purge or discard removes the bytes from the live store and every index. Record what stays in SQLite free pages, the WAL and backups. Do not claim a secure erase. Source: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c.
- R-ML2-22: Escape the user-controlled profile name in confirm text. Render it as text, not markup. Source: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c.
- R-ML2-23: The audit row holds only state, ids and time, never snapshot content. Source: Dev Security gate GATE-meldilorn-pr2-fee6b4d.md, sha256 9e93d60a3b3f296b8aab7b5715f6c16e9ceb0a906028bd6aea81a88be805137c.
- R-ML2-24: An edit during Pending does not change the snapshot, so on Keep a redacting edit still hands over the old text. The UI says this, and a test covers it. Source: Dev Security gate GATE-meldilorn-pr2-9104366.md, sha256 2cad453e142cd33f9c7c888b01e886a5ac95ea0d0f889ab6da83bd37c7a0c85e.
- R-ML2-25: If the no-answer audit row is missing, the next open writes it, idempotent by pending id. Source: Dev Security gate GATE-meldilorn-pr2-9104366.md, sha256 2cad453e142cd33f9c7c888b01e886a5ac95ea0d0f889ab6da83bd37c7a0c85e.

## 9. Architecture lesson

Isolation is the default data rule. Sharing is a named, logged, reversible exception. Put the store behind a port so the rule stays in the core when the file format changes.
