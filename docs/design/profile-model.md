# Profile and Versioning Model

- RFC ID: RFC-0004
- Owner: Dev Data. Reviewers: Dev Architect, Dev Design.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0002, ADR-0006, ADR-0012. PRD R-PROF-1 to R-PROF-8, R-WF-3, R-OFF-5, R-OFF-6, R-MEM-3 to R-MEM-5, R-SAFE-5. Phase 3 Q3, Q7, Q22, Q23.

## 1. Summary

A profile is two text files in a local Git repo. The profile file says what the owner wants. The lockfile pins what ran. A save creates a new version. The files are the truth. A database may only cache an index (ADR-0002).

## 2. Context and problem

The UI and a code editor must change the same profile (PRD R-WF-3). A past version must be reproducible (PRD R-PROF-6). The file must contain no secrets (PRD R-SAFE-5).

## 3. Goals and non-goals

- Goals: save, diff, roll back, copy, export, and import. Keep domain behavior out of the core.
- Non-goals: no Git commands in the simple UI. No secrets in the export. No industry rules in the core (PRD R-PROF-8).

## 4. Proposed design

### 4.1 Files

PROPOSED names, not an accepted schema:

- `<id>/profile.json` holds intent.
- `<id>/profile.lock.json` holds pins and content hashes.
- Git history is the version list. The UI commits. The simple UI does not show Git words (ADR-0002).

ADR-0012 (Zachary, 2026-12-05, phase 3 Q3): the profile file and the lockfile are strict JSON (RFC 8259, https://www.rfc-editor.org/rfc/rfc8259). The codec sits behind a port. YAML is not a product encoding.

### 4.2 Profile contents

The profile holds:

- Identity: profile id, owner id, name, optional note (PRD R-PROF-1, R-AUTH-2).
- Modules: model, decision model, tools, memory mode, workflow graph, policy rules.
- Prompts and personas (ADR-0002, PRD R-PRM-1).
- Offline: a flag `offline_only` (PRD R-OFF-5) and a derived readiness list (PRD R-OFF-6).
- Memory sharing: empty by default. Each opt-in names the other profile and the scopes (PRD R-MEM-4).
- Sandbox: optional default adapter, only from adapters the module manifest allows (PRD R-SAFE-8).

The core has no fields for an industry. A domain profile is an ordinary profile with domain modules and prompts (PRD section 4.1, R-PROF-8).

### 4.3 PROPOSED shape

This shape is an illustration. It is not a schema decision.

```json
{
  "schema_version": 0,
  "profile_id": "01EXAMPLE",
  "owner_id": "local-owner",
  "name": "Software development",
  "note": "optional",
  "offline_only": false,
  "modules": {
    "model": { "id": "ollama", "range": "1" },
    "tools": [],
    "memory": { "mode": "session" },
    "workflow": { "nodes": [], "edges": [] },
    "policy": { "rules": [] },
    "prompts": [],
    "personas": []
  },
  "memory_sharing": []
}
```

The lockfile pins `version` and `hash` for each module id.

### 4.4 Versions

WHEN the owner saves, the profile engine writes the files and creates a version with a timestamp and an optional note (PRD R-PROF-1).

The diff view uses plain words, not a raw patch, for the simple UI (PRD R-PROF-2). Phase 3 Q22 (Zachary, 2026-12-05): the plain-language dictionary is closed and versioned. The decision does not list the words. Advanced mode has the control "Show the text change".

Rollback restores an old tree as a new version. It does not delete later versions (PRD R-PROF-3). One exception: WHEN the current profile is offline only AND the chosen version has `offline_only` false or no `offline_only` field, the new version keeps `offline_only` true. Every other restored field stays as in the old tree. The lock bytes stay exact. In every other case the restored tree stays byte-equal to the old tree.

Copy writes a new profile id and a new history (PRD R-PROF-4).

### 4.5 Export and import

Export writes the profile file and the lockfile. It omits secrets. It checks that no string matches a known secret value before it writes (PRD R-PROF-5, R-SAFE-5). Import reads those files, checks the schema, and opens a new history. Import does not run modules until trust and permission checks pass. Phase 3 Q7: import rewrites the owner id to the local owner id.

### 4.6 Templates

First starter templates are software development, research, and CAD and simulation (Q6, PRD R-PROF-7). They are data files. They are not core branches. Other PRD examples stay examples.

### 4.7 Resolver

The resolver reads ranges and writes pins. It refuses a pin it cannot hash. A later upgrade shows the diff and waits (PRD R-MOD-4).

### 4.8 Errors

- A schema error names the field.
- Phase 3 Q23 is a selected option (team pick). An outside edit stops at save. The choices are "Keep mine", "Keep theirs", and "Save as copy". There is no auto-merge yet. Dev Tech Lead logged this batch 1 card at 1:11 PM CT on 2026-12-05. The same log note covers phase 3 Q24. The simple UI does not say "merge conflict" without those labels. These labels are not the sharing-dialog labels in phase 3 Q9.
- A missing lock pin blocks a run that asks for reproducibility. The UI offers a resolve action.

## 5. Alternatives considered

ADR-0002 already compared Git files, database rows, and a lockfile. This design follows option D. A database index is a cache. If the cache and the files disagree, the files win.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-PROF-1 | Save twice. Assert two versions. The second has a timestamp. The note is present only when set. |
| R-PROF-2 | Two fixtures differ by one tool. The plain diff names that tool. |
| R-PROF-3 | Roll back. Assert a new version whose tree equals the old tree, and assert the later version still exists. One exception: when the current profile is offline only and the old flag is false or missing, the new version keeps `offline_only` true and keeps every other restored field. The lock bytes stay exact. |
| R-PROF-4 | Copy. Assert a new id and a history of one version. |
| R-PROF-5 | Export a profile that references a secret by name. Assert the name is present and the value is absent. |
| R-PROF-6 | The lockfile hash matches the module bytes for the pinned version. |
| R-PROF-7 | The template set includes the three Q6 names and no industry branch in core code. |
| R-PROF-8 | A core-crate test fails if a domain name is hard-coded in the kernel. PROPOSED list: the template names may appear only under a templates path. |
| R-WF-3 | Write a workflow change through the UI port and through a file write. Assert equal files. |
| R-OFF-5 | `offline_only` true blocks a module network grant. |
| R-OFF-6 | Readiness lists each module that needs the network. |
| R-MEM-4 | A sharing opt-in appears in the diff text. |
| R-SAFE-5 | A save that includes a raw secret value fails. |

## 7. Rollout and migration

Schema version starts at 0 when the product store is built. A later schema change is a change folder plus a migration that reads the old file and writes a new version. It does not rewrite history in place.

## 8. Risks and open questions

- ADR-0012 picks strict JSON. YAML is not the product encoding.
- Phase 3 Q22 says the plain-language dictionary is closed and versioned. The word list is not in the decision.
- Phase 3 Q23 sets the save conflict choices. Auto-merge is not in this phase.

## 9. Architecture lesson

Store intent apart from resolution. The profile says what the owner wants. The lockfile says what ran. History keeps both.
