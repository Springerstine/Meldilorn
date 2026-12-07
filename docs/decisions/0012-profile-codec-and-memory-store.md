# ADR-0012: Profile file codec and memory store

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev Data. Reviewers: Dev Architect, Dev Security.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0002, ADR-0006. Phase 3 Q3 and Q6. `../design/profile-model.md`. `../design/data-and-memory.md`.
- **Selected option (team pick):** profile files are strict JSON. The codec sits behind a port. SQLite is the default `MemoryPort`. One SQLite file per profile. Picked 2026-12-05.

## Context and problem

ADR-0002 stores each profile as a text file plus a lockfile. The file encoding was still open. JSON and YAML were both options. Memory rows sit behind `MemoryPort`. A local SQLite file per install was PROPOSED and not accepted. The product store cannot start until both picks exist.

## Decision drivers

- The UI and a text editor must read the same profile file.
- A codec change must not rewrite the profile engine.
- Profile files stay the truth. A database does not replace them (ADR-0002).
- Memory stays per profile. Offline use must work (PRD R-OFF-1).
- One owner. The store must still keep an owner id (PRD R-AUTH-2).

## Options

### Option A: Strict JSON profile files, codec behind a port

**Plain summary:** The profile file and the lockfile are strict JSON (RFC 8259, https://www.rfc-editor.org/rfc/rfc8259). A port encodes and decodes the bytes. The rest of the core calls the port.
- Pros: Rust `serde_json` and the UI both read JSON. RFC 8259 names one syntax. A later codec can replace the port. Callers stay the same.
- Cons: Comments are not in the JSON syntax. A hand edit must be valid JSON. Duplicate keys are a known interoperability risk (RFC 8259). The codec must reject them. This pass does not name the reject rule in code.

### Option B: YAML profile files

**Plain summary:** The profile file is YAML. Humans can add comments.
- Pros: Comments and a lighter look for hand edits.
- Cons: YAML has more syntax than this store needs. Two parsers can disagree. The draft docs already use JSON examples.

### Option C: Owner picks JSON or YAML per file

**Plain summary:** Each profile names its encoding.
- Pros: A user can keep a favorite format.
- Cons: Two codecs, two diff paths, and two tests for every save. The simple UI must hide that choice.

### Option D: SQLite as the default MemoryPort, one file per profile

**Plain summary:** Memory rows live in a SQLite file (https://www.sqlite.org/). Each profile has its own file. The profile JSON files stay the truth for settings.
- Pros: One file matches the profile boundary. A copy of a profile can include its memory file. A query for another profile does not open that file. SQLite runs in-process and offline.
- Cons: The file is not a text diff. WAL and free pages can keep old bytes. The design does not claim a secure erase. A fake in-memory adapter remains for kernel tests. It is not the product default.

### Option E: One SQLite file for the whole install

**Plain summary:** Every profile's memory rows share one database file. A column holds the profile id.
- Pros: One file to back up. A cross-profile query is local.
- Cons: A mistake in a filter can leak another profile's rows. Backup and delete must filter every path. This was the earlier PROPOSED shape. It is not the pick.

### Option F: Memory notes inside the profile Git file

**Plain summary:** Memory bytes live in the profile JSON.
- Pros: One history for settings and notes.
- Cons: Large notes bloat Git history. ADR-0002 already keeps the database as a cache or a store, not as the profile truth.

## Decision outcome

**Option A for profile files. Option D for memory.**

Profile files are strict JSON. The codec sits behind a port. Callers do not parse JSON themselves. The lockfile uses the same codec. YAML is not a product encoding.

SQLite is the default `MemoryPort` adapter. The product default is one SQLite file per profile. Profile JSON files remain the truth for settings (ADR-0002). SQLite stores memory rows. It does not replace the profile file.

A fake in-memory adapter may back kernel tests. It is not the product default.

## Consequences

- Good: P3-2 can use one encoding. P3-3 can use one memory file layout.
- Good: A codec swap stays inside the port.
- Bad: Hand editors must write strict JSON.
- Bad: SQLite free pages, the WAL, and backups can keep deleted bytes. The product does not claim a secure erase.
- This ADR does not move profile history into SQLite. That would reopen ADR-0002. It does not.

## Architecture lesson

Put the file syntax behind a port. Keep the profile text as the source of truth. Give each profile its own memory file so a missing filter cannot read another profile.

## Selected option (team pick), 2026-12-05

**Pick:** Phase 3 Q3 and Q6. Profile files are strict JSON. The codec sits behind a port. SQLite is the default `MemoryPort`. One file per profile.

**Pros:**
- One syntax for the UI and for code.
- The port hides the parser.
- One memory file per profile matches the isolation rule.

**Cons:**
- No comments in the profile file.
- SQLite is not a line diff. Deleted bytes can remain in free pages and the WAL.

**Architecture lesson (to explain to an employer):**
> I kept configuration as text and put the parser behind a port. Memory uses a separate SQLite file per profile. The database cannot become the profile. A query for one profile opens only that file.
