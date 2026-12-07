# ADR-0002: Profile storage and versioning

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Data. Reviewers: Dev Architect, Dev Design.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Option D, profile file + lockfile with version history in local Git (as recommended).** Picked Nov 29, 2026, 8:27 AM CT.

## Context and problem

A harness profile holds all choices for one job: models, tools, prompts, personas, workflow, memory settings, safety rules, and module versions. Profiles must be saved, versioned, compared, rolled back, copied, exported, and imported (PRD R-PROF-1 to R-PROF-6). The UI and code must edit the same profile (R-WF-3). We must decide how to store profiles and their versions.

## Decision drivers

- Code users and UI users edit one source of truth.
- Diff and rollback must be simple and trustworthy.
- Exact reproduction of a past version (same module versions).
- Works offline. No secrets inside profile files (R-SAFE-5).

## Options

### Option A: Declarative files in Git
**Plain summary:** Each profile is a text file (YAML or JSON) with a schema. A local Git repo keeps the history. The UI writes the file and makes a commit.
- Pros: Diff, history, rollback, and branching come free. Easy to read, review, and share. Works offline. Same model as docs-as-code.
- Cons: The UI must hide Git from non-technical users. Merge conflicts can happen if two edits collide. Git does not pin module versions by itself.

### Option B: Database rows with a version table
**Plain summary:** Profiles live in a database (for example SQLite). Each save adds a row in a versions table.
- Pros: Easy for the UI to query and edit. Fast. No Git needed.
- Cons: Hard to diff and review as text. Export and sharing need extra code. Code users cannot just edit a file.

### Option C: Profile file plus lockfile
**Plain summary:** The profile file names the modules and ranges ("any 1.x model module"). A second file, the lockfile, pins exact versions and content hashes, like `package-lock.json` or `uv.lock`.
- Pros: Exact reproduction of a past run. Safe, visible upgrades (R-MOD-4). Tamper check through hashes.
- Cons: More ideas to learn. Needs a resolver that turns ranges into exact pins.

### Option D (A + C)
**Plain summary:** Profile file + lockfile, both stored in a local Git repo. The UI saves both and commits.
- Pros: All pros of A and C.
- Cons: Most build work of the options. The UI must explain "upgrade" in plain words.

## Recommendation

**Option D (A + C).** Profiles are schema-checked files with a lockfile, kept in local Git. The UI does the Git work. A database may cache an index for fast search, but the files are the truth. [OUR ANALYSIS]

## Consequences (D picked)
- Good: Matches the docs method. Profiles become specs that agents can read.
- Bad: We must write a resolver and a plain-language diff view.
- Follow-up: Profile schema in `../design/profile-model.md`.

## Architecture lesson

**Configuration is code.** If a setting changes behavior, treat it like code: store it as text, keep its history, review changes, and pin its dependencies. Separate **intent** ("use a 1.x model module") from **resolution** ("use version 1.4.2 with this hash"). Intent is for humans; resolution is for reproducibility.

## Zachary's pick (2026-11-29)

**Pick:** Option D, profile file + lockfile with version history in local Git (as recommended).

**Pros:**
- Diff, history, and rollback come from Git.
- The lockfile pins exact module versions and hashes, so a past profile version reproduces.
- Profiles are text, so humans, the UI, and AI agents edit one source of truth.
- Fits the Rust core: Cargo uses the same `Cargo.toml` + `Cargo.lock` pattern (https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html).

**Cons:**
- We must build a resolver and a plain-language diff view.
- The UI must hide Git from non-technical users.
- Merge conflicts are possible when two edits collide.

**Architecture lesson (to explain to an employer):**
> I treated configuration as code. A profile is a text file with a schema, kept in version control. I split intent from resolution: the profile says what the user wants, and a lockfile pins exactly what ran. That is the same pattern Cargo and npm use, and it makes every past setup reproducible.
