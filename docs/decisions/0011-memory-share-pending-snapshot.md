# ADR-0011: Hidden snapshot while sharing turn-off is pending

- Status: ACCEPTED (2026-11-30)
- Date: 2026-11-30
- Owner: Dev Data. Reviewers: Dev Security, Dev Architect.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0002, ADR-0006. PRD R-MEM-5, R-AUTH-2. `../design/data-and-memory.md`.
- **Zachary's pick:** his words (Nov 30, 2026, 12:55 PM CT): "Go with best practices". Dev Tech Lead (an agent) mapped "Go with best practices" to the two recommended options on the card below. An earlier same-day line was: "keep working with the recommended options."

## Context and problem

Turn-off pauses the other profile's live read at the start (PRD R-MEM-5, Update 2026-11-30). The owner then chooses Keep, Delete, or Cancel. The owner may also give no answer. The system must hold the shared source during that wait. The hold must survive a restart. It must not choose Delete by itself.

## Decision drivers

- Keep must hand over the bytes from the turn-off instant, except rows the owner deleted.
- A source write after that instant must not enter the kept copy.
- Cancel must restore sharing from the live source.
- Other profiles must not read the hold.
- No answer must stay paused. It must not auto-Delete.

## Options

### Option A: Hidden snapshot

**Plain summary:** At the turn-off instant the system takes a snapshot of the shared source. Only the owner can read it. Other profiles cannot read it.
- Pros: The live source can still change for the owner. Keep has a fixed copy from the turn-off instant. Cancel can discard the snapshot and restore the live source. A restart can keep the same snapshot. The system does not lock the owner's writes.
- Cons: Two records exist during the wait: the live source and the snapshot. The snapshot uses space until Keep, Delete, or Cancel. A query or an export must not show the snapshot to another profile.

### Option B: Lock the shared data

**Plain summary:** At the turn-off instant the system freezes the shared scope. No write lands until the owner answers.
- Pros: One record. Keep and the live bytes are the same record. No second copy to hide.
- Cons: The owner cannot write to that scope while the choice is pending. A restart keeps the lock. A long wait blocks the source.

### Option C: Hide your deletions from the other profile

**Plain summary:** The system keeps a held view of the shared source. Deletes are applied to that held view. The system does not take a full owner-only snapshot and it does not lock writes.
- Pros: A deleted row leaves the held view. The view can be smaller than a full snapshot.
- Cons: An edit can still change the held view. Keep does not freeze every value at the turn-off instant. This option is not the pick.

## Decision outcome

**Hidden snapshot (Option A).**

When the owner starts turn-off, the system takes an owner-only hidden snapshot of the shared source. Other profiles cannot read that snapshot. The other profile's live read is already paused.

- Cancel restores sharing from the live source and discards the snapshot.
- Keep hands the snapshot to the receiving profile. That hand-over is the static kept copy. Keep uses values as of the turn-off instant. **Update (2026-12-05, phase 3 Q9, Zachary):** the dialog labels are "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". "Decide later" is Esc or a dialog close. The outcomes in this ADR stay the same. There is no second confirm. Test 8 asserts these labels. The earlier PROPOSED Keep sentence is not the test string. That sentence was: "This step is irreversible. {receiving profile name} receives this static copy. Rows you edited after turn-off keep their old text. Only a delete removes a row from this copy."
- During Pending, an owner delete also removes that row from the snapshot. An edit does not change the snapshot.
- Delete purges the snapshot and ends the share. The source profile's own rows stay unchanged. The receiving profile gets no kept copy. This decision does not use the term "shared copy."
- No answer keeps the snapshot paused across restarts. The system does not choose Delete.
- Each step writes an audit row. The row has no snapshot content.
- Esc or a dialog close is No answer. Only an explicit Cancel control restores sharing.
- A read that is running at the turn-off instant ends or is refused.

## Consequences

- Good: Keep, Cancel, and a restart each have one clear record.
- Good: The live source stays writable for the owner.
- Bad: The store must mark the snapshot so a normal profile query does not return it.
- A source write after the turn-off instant does not enter the kept copy. An owner delete during Pending does remove that row from the snapshot.

## Architecture lesson

Hold the bytes you may hand over in a separate hidden record. Let an erasure delete pass through, so a deleted row does not stay in the hold. Do not let an edit change the held values. Do not lock the live source for the whole wait. Write an audit row for each step so a restart resumes the same state.

## The card

Title: "Meldilorn sharing turn-off: confirm two choices".

Q1: "How should your data be held while a turn-off is pending?"
Recommended: "Hidden snapshot that only you can see."
Other options: "Lock the shared data." "Hide your deletions from the other profile."

Q2: "If I delete or edit a row while a turn-off is pending?"
Recommended: "Deletes also remove the row from the snapshot, but edits don't."
Other options: "Freeze everything as of turn-off." "Deletes and edits both flow into the snapshot."

Zachary's reply, Nov 30, 2026, 12:55 PM CT: "Go with best practices"

Dev Tech Lead (an agent) mapped "Go with best practices" to the two recommended options.

## Zachary's pick (2026-11-30)

**Pick:** the two recommended options. A hidden snapshot that only the owner can see. During Pending, a delete also removes the row from the snapshot, but an edit does not. Keep hands over values as of the turn-off instant, except rows the owner deleted.

**Zachary's pick:** those two recommended options. His words (Nov 30, 2026, 12:55 PM CT): "Go with best practices". Dev Tech Lead (an agent) mapped that reply to the two recommended options. An earlier same-day line was: "keep working with the recommended options."

## Agent design, ACCEPTED (2026-12-05)

**Update (2026-12-05, phase 3 Q10, Zachary):** Zachary accepted this list. The card did not ask about these rules. He accepts them now. The same list is in `../design/data-and-memory.md` and in the PRD. Tests 9, 10, and 11 use this list. The accepted parts of tests 4 and 6 use it too.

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
