# Meldilorn Docs (DTL-9)

- **Name (November Q10, Nov 29, 2026, 9:56 AM CT):** Meldilorn; short name **Meldi**. CLI `meldi`. Crate prefix `meldi-` (for example `meldi-core`). Quick check Nov 29, 2026: `meldi`, `meldilorn`, and `meldi-core` are free on crates.io, PyPI, and npm (404). Not reserved. **Update (2026-12-05, phase 3 Q1, selected option):** On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. Do not reserve the names before public launch. Phase 3 Q2 is a selected option (team pick). The trademark step is a team knockout search (USPTO and the web) for "Meldilorn" and "meldi" in software. No lawyer clearance. The November sentence that required legal advice stays here so the change is visible. That sentence is superseded for the name search by phase 3 Q2.

- Status: Phase 3 draft. This Git repo exists. Design docs are drafts. Spikes S1, S2, and S3 are recorded in `changes/`. The desktop shell scaffold is in `app/`. `app/meldi-core` checks one read grant and opens one host file. The container tier emits no mount. The rest of the product core is not built yet. The build order is `design/phase3-build-plan.md`.
- Method: Spec-anchored docs-as-code (picked by Zachary, Nov 29, 2026, 8:20 AM CT).
- Home: Markdown files in this Git repo. A read-only docs site comes later.
- License (decided Nov 29, 2026, 8:51 AM CT): dual **Apache 2.0 or MIT**, SPDX expression `Apache-2.0 OR MIT`. This follows the common Rust convention (Rust API guidelines: https://rust-lang.github.io/api-guidelines/necessities.html). Not legal advice; get legal review before the public launch.
- Docs site (Q11): LOCAL ONLY for now (Q11, Nov 29, 2026, 9:56 AM CT). Preview the docs on this computer only, for example with mdBook (Rust): `mdbook serve` serves the book at localhost:3000 by default (https://rust-lang.github.io/mdBook/cli/serve.html ; crate `mdbook` 0.5.4). Tool choice and command are PROPOSED. No hosting, no GitHub Pages, no paid plan. Hosting can be revisited later with Zachary's OK.
- Owner model (decided Nov 29, 2026, 8:51 AM CT): single owner; no accounts or roles in the MVP.
- Language: ASD-STE100 Simplified Technical English. Use short sentences and active voice.
- Base research is not included in this doc set.
- Language default: Rust for core, built-in modules, model clients, and UI (ADR-0003, ADR-0007, ACCEPTED). Python only as an isolated sidecar fallback in its own container.

## 1. What this doc set does

These docs say what the harness must do and how we will build it. Humans and AI coding agents read the same files. The specs stay true after the code ships.

## 2. Doc-set map

| Path | Doc | Owner | Reviewers | Status |
|---|---|---|---|---|
| `vision/press-release-faq.md` | Vision (PR/FAQ) | Dev Architect | Dev Design; Zachary approves | Draft v0.1 |
| `prd/prd-v0.1.md` | Product requirements (EARS criteria) | Dev Design | Dev Architect, Dev AI Harness | Draft v0.1 |
| `decisions/0001-module-plugin-boundary.md` | ADR: module plug-in boundary | Dev Architect | Dev Security, Dev AI Harness | ACCEPTED 2026-11-29 (hybrid) |
| `decisions/0002-profile-storage-and-versioning.md` | ADR: profile storage and versioning | Dev Data | Dev Architect, Dev Design | ACCEPTED 2026-11-29 (file + lockfile) |
| `decisions/0003-core-language.md` | ADR: core language | Dev Architect | Dev AI Harness | ACCEPTED 2026-11-29 (Rust) |
| `decisions/0004-orchestration-model.md` | ADR: orchestration model | Dev AI Harness | Dev Architect, Dev Design | ACCEPTED 2026-11-29 (graph + agent-loop steps) |
| `decisions/0005-third-party-module-sandboxing.md` | ADR: third-party module sandboxing | Dev Security | Dev Architect, Dev Networking | ACCEPTED 2026-11-29; AMENDED BY 0008 |
| `decisions/0006-application-architecture.md` | ADR: application architecture style | Dev Architect | Dev AI Harness, Dev Data, Dev Security | ACCEPTED 2026-11-29 (microkernel + hexagonal) |
| `decisions/0007-ui-stack.md` | ADR: UI stack | Dev Design | Dev Architect, Dev AI Harness | ACCEPTED 2026-11-29 (Rust UI). Leptos CSR in Tauri is ADR-0010 (ACCEPTED 2026-12-04). |
| `decisions/0008-sandbox-backends.md` | ADR: sandbox backends (amends 0005) | Dev Security | Dev Architect, Dev Networking, Dev AI Harness | ACCEPTED 2026-11-29 (tiered, swappable SandboxPort) |
| `decisions/0009-trust-verification.md` | ADR: trust verification (TrustPort) | Dev Security | Dev Architect, Dev Networking | ACCEPTED 2026-11-29 (project or owner key; swappable verifiers) |
| `decisions/0010-desktop-shell-if-dioxus.md` | ADR: desktop shell after the framework pick | Dev Design | Dev Architect, Dev Networking | ACCEPTED 2026-12-04 (Option A, Leptos CSR in a Tauri shell) |
| `decisions/0011-memory-share-pending-snapshot.md` | ADR: hidden snapshot while sharing turn-off is pending | Dev Data | Dev Security, Dev Architect | ACCEPTED 2026-11-30 (hidden snapshot). Agent design list ACCEPTED 2026-12-05 (phase 3 Q10). |
| `decisions/0012-profile-codec-and-memory-store.md` | ADR: profile file codec and memory store | Dev Data | Dev Architect, Dev Security | ACCEPTED 2026-12-05 (strict JSON; SQLite, one file per profile) |
| `decisions/0013-product-workspace.md` | ADR: one product workspace | Dev Architect | Dev Design, Dev Security | ACCEPTED 2026-12-05 (grow `app/`) |
| `decisions/0014-core-process-and-bind.md` | ADR: core process and bind address | Dev Networking | Dev Security, Dev Architect | ACCEPTED 2026-12-05 (localhost service; private bind later) |
| `decisions/0015-hybrid-signatures.md` | ADR: hybrid signatures | Dev Security | Dev Architect, Dev Networking | ACCEPTED 2026-12-05 (Ed25519 and ML-DSA-65) |
| `decisions/0016-module-protocol-and-schemas.md` | ADR: module protocols and config schemas | Dev Architect | Dev AI Harness, Dev Security | ACCEPTED 2026-12-05 (MCP; JSON-RPC 2.0; schemars 1.x) |
| `decisions/0017-local-models-and-embeddings.md` | ADR: local generation model and embeddings | Dev AI Harness | Dev Data, Dev Architect | ACCEPTED 2026-12-05 (two local models; embedding candidates) |
| `decisions/0018-laya-confidence-measure.md` | ADR: Laya confidence measure | Dev AI Harness | Dev Architect | ACCEPTED 2026-12-05 (option B, `confidence_entropy_v1`) |
| `decisions/0019-private-staging-copy.md` | ADR: private staging copy | Dev Security | Dev Architect, Dev Networking | ACCEPTED 2026-12-10 (Option A with D, fail closed) |
| `decisions/0020-adapter-crates.md` | ADR: adapter crates for the model client and the file store | Dev Architect | Dev Security, Dev Design | ACCEPTED 2026-12-11 (Option B). Zachary approved Option B on 2026-12-11 at 08:53 CT. The approval is an owner chat decision. |
| `decisions/0021-trust-verifier.md` | ADR: built-in trust verifier | Dev Security | Dev Architect, Dev Networking | ACCEPTED 2026-12-11 (Option A). Zachary approved Option A on 2026-12-11 at 11:21 CT. |
| `decisions/0022-looped-transformer-runtime.md` | ADR: looped transformer runtime | Dev AI Harness | Dev Architect, Dev Security | ACCEPTED 2026-12-18 (Option A). Zachary Springer selected Option A on 2026-12-18 at 6:25 AM CT. |
| `decisions/0023-hosted-model-key-store.md` | ADR: hosted model key store and client | Dev Security | Dev Architect, Dev Networking, Dev AI Harness | ACCEPTED 2026-12-28 (Option A). Zachary's pick: Option A. |
| `decisions/0024-math-research-module.md` | ADR: math research module | Dev Architect | Dev AI Harness, Dev Security, Dev Data | ACCEPTED 2026-12-28. Accepted by Zachary Springer, Dec 28, 2026 6:35 PM ET (Dev Tech Lead chat). |
| [`decisions/0025-meldilorn-backend.md`](decisions/0025-meldilorn-backend.md) | ADR: Meldilorn as the backend for AGInt | Dev Architect | Dev Security, Dev AI Harness | ACCEPTED 2027-01-01. Pointer to [`integration/ADR-0025-meldilorn-backend.md`](integration/ADR-0025-meldilorn-backend.md). |
| [`integration/README.md`](integration/README.md) | AGInt frontend integration plan | Dev Architect | Dev Design, Dev Security | Future work. No build until the owner gives the command. |
| `design/README.md` | Design doc index | Dev Architect | All | Draft |
| `design/rfc-template.md` | RFC template for design docs | Dev Architect | All | Template |
| `design/c4-context-and-containers.md` | C4 level 1 and 2 diagrams | Dev Architect | All | Draft |
| `design/module-architecture.md` | Module and plug-in architecture | Dev Architect | Dev AI Harness, Dev Security | Draft |
| `design/agent-runtime-and-models.md` | Agent runtime and model routing | Dev AI Harness | Dev Architect, Dev Data | Draft |
| `design/profile-model.md` | Profile and versioning model | Dev Data | Dev Architect, Dev Design | Draft |
| `design/ui-ux-spec.md` | UI/UX spec | Dev Design | Dev AI Harness, Dev Security | Draft |
| `design/security-and-sandboxing.md` | Security and sandboxing | Dev Security | Dev Architect, Dev Networking | Draft |
| `design/data-and-memory.md` | Data and memory | Dev Data | Dev AI Harness, Dev Security | Draft |
| `design/deployment.md` | Deployment | Dev Networking | Dev Security | Draft |
| `design/phase3-build-plan.md` | Phase 3 product build order | Dev Architect | Dev Design, Dev Security | Draft. It does not add a decision. |
| `design/trademark-knockout.md` | Phase 3 Q2 team knockout search | Dev Architect | Dev Security | Record. It is not legal advice. |
| `design/spikes/s2b-results.md` | Spike S2b graph and diff measurements | Dev Design | Dev Architect | Measured. Option A accepted in ADR-0010. |
| `design/spikes/s3-results.md` | Spike S3 sandbox tier results | Dev Security | Dev Architect | Measured. The spike does not ship an adapter. |
| `design/looped-transformer-bench.md` | 16 GB CPU-only looped-transformer benchmark runbook | Dev AI Harness | Dev Security | Draft. No weight is pinned. |
| `follow-ups.md` | Product-build carries from spike S2b | Dev Design | Dev Architect, Dev Security | Open |
| `open-questions.md` | Open questions for Zachary | Dev Architect | All | Live |
| `changes/_template/` | Change folder template | Dev Architect | All | Template |
| `specs/` | Living specs, one folder per capability | Capability owner | All | Empty |
| `../AGENTS.md` | Guide for AI coding agents | Dev Architect | Dev Security | Draft v0.1 |

## 3. Owners

| Specialist | Owns |
|---|---|
| Dev Architect | Vision, module architecture, C4 diagrams, ADR list, open questions, AGENTS.md |
| Dev AI Harness | Agent runtime, model providers, router and classifier slot, orchestration ADR |
| Dev Data | Profile model, versioning, memory, data retention |
| Dev Networking | Deployment, private network access, updates, backups |
| Dev Security | Threat model, sandboxing, permissions, approvals, supply chain |
| Dev Design | PRD, personas, UI/UX spec |

Zachary approves the PR/FAQ, the PRD, and each ADR. An agent's approval is not Zachary's approval.

## 4. Change workflow

We use OpenSpec-style change folders. Source: https://openspec.dev/docs/schemas/spec-driven and https://github.com/Fission-AI/OpenSpec/blob/main/docs/concepts.md

1. **Size check.** A small fix needs only an issue or a one-line note. A feature or a module contract change needs a change folder.
2. **Make the folder.** Copy `changes/_template/` to `changes/<kebab-case-name>/`.
3. **Write `proposal.md`.** State why, what changes, the appetite (time box), and the no-gos. ("Appetite" and "no-gos" come from Shape Up: https://basecamp.com/shapeup/1.5-chapter-06)
4. **Write the delta spec.** Put it in `changes/<name>/specs/<capability>/spec.md`. Use `ADDED`, `MODIFIED`, and `REMOVED` sections. Write each requirement in EARS form: "WHEN <event> THE SYSTEM SHALL <result>". (EARS: https://alistairmavin.com/ears/)
5. **Write `design.md`** if the change needs a design. Use `design/rfc-template.md`.
6. **Write `tasks.md`.** List small tasks. Link each task to a requirement.
7. **Add an ADR** in `decisions/` for each real decision. Use the MADR form (https://adr.github.io/madr/). Give options, pros, cons, a recommendation, and an architecture lesson. Label the answer. Use "Own words" for typed text only. Use "Selected option (team pick)" or "Selected option (not the team pick)" for a card.
8. **Open a pull request** (after the repo exists). Owner and reviewers review. Zachary approves the scope and any ADR. Dev Security reviews any change to permissions, sandboxing, network exposure, or secrets.
9. **Build.** Code and tests follow `tasks.md`. Each EARS criterion gets a test.
10. **Archive.** Merge the delta into `specs/<capability>/spec.md`. Move the change folder to `changes/archive/YYYY-MM-DD-<name>/`.

## 5. Rules for all docs

- Cite a URL for each external claim. Mark unchecked claims "[UNVERIFIED]". Mark opinion "[OUR ANALYSIS]".
- Do not invent benchmarks or numbers. Mark targets "PROPOSED".
- Do not put secrets in any doc. Refer to secrets by name only.
- Do not create, push, or change the visibility of a Git repo without Zachary's explicit OK.
