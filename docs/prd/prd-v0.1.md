# PRD v0.1: Meldilorn Modular AI Agent Harness

- Owner: Dev Design. Reviewers: Dev Architect, Dev AI Harness. Approver: Zachary.
- Status: Draft v0.1. Not approved.
- Requirement form: EARS ("WHEN <event> THE SYSTEM SHALL <result>"; also "THE SYSTEM SHALL", "WHILE", "IF ... THEN"). Source: https://alistairmavin.com/ears/ ; Kiro use of EARS: https://kiro.dev/docs/specs/feature-specs/requirements-first/
- Rule: All numbers in this PRD are **PROPOSED** targets. None are measured. No benchmarks are claimed.
- Priority: P0 = MVP. P1 = v1. P2 = later.

## 1. Problem

Agent tools are either code-only (flexible, but hard for non-programmers) or visual-only (easy, but rigid). Different jobs need very different agent setups. Users cannot easily save, version, compare, and share a full setup per job.

## 2. Goals

- G1. Every major part (model, router, tool, memory store, workflow step, policy, UI panel) is a replaceable module with a stated contract.
- G2. Technical and non-technical users can change the same parts: in code or in the UI.
- G3. A harness profile is the core saved object. It is versioned, comparable, reversible, copyable, and portable.
- G4. Local models, hosted APIs, and small router/classifier models work through one model layer.
- G5. Safety and approval rules are part of each profile.
- G6. It runs on one computer or on a self-hosted server, with no public exposure by default.
- G7. It serves Zachary first (the MVP has one user) and is ready for open source later.
- G8. It works for **any industry or domain**, not only engineering or film. A **domain profile** is a harness profile tailored to one field or job. (Q1, Zachary, Nov 29, 2026, 8:47 AM CT.)
- G9. It works **fully offline** with local models and local modules. (Q3, Zachary, Nov 29, 2026, 8:47 AM CT.)

## 3. Non-goals (for v0.1 to v1)

- NG1. Multi-tenant hosting or a SaaS service.
- NG2. A public module marketplace or registry before the open-source launch (November Q4: owner and local folders only until then). Phase 3 Q4 is the product workspace. It is a different question.
- NG3. A native mobile app. (A phone browser view for approvals is P2.) A **desktop app is in scope** (Tauri wrapper; Q2, Zachary, Nov 29, 2026, 8:47 AM CT).
- NG4. Model training or fine-tuning inside the harness.
- NG5. Public internet exposure by default.
- NG6. Paid features or billing.
- NG7. Full replacement of domain tools (for example CAD, video editing, accounting, or lab software). The harness calls them; it does not replace them.

## 4. Users and personas

**MVP user (Q1, Zachary, Nov 29, 2026, 8:47 AM CT):** Zachary only. **Product scope:** every industry. The personas below are **roles**, not industries. Industry examples are **examples only**; they do not limit scope.

### 4.1 Domain profile (concept)
A **domain profile** is a harness profile tailored to one field or job. It bundles the models, tools, prompts and personas, workflow, memory settings, and safety rules that fit that domain. Any user can create one, copy one, or start from a template. The core has no built-in industry logic; domains come only from profiles and modules.

### 4.2 Personas (roles)

| ID | Persona | Technical level | Main job | Key needs |
|---|---|---|---|---|
| P-PWR | **Power user (Zachary; MVP user)** | High | Build, tune, and compare many domain profiles | Swap any module; mix local and hosted models; use a router; versions and diffs; strict approvals; full offline use |
| P-PRO | **Domain professional** (any field) | Low to high in code; high in the domain | Use an agent inside their own field's tools and files | Domain tools as modules; local models for private data; approvals before risky actions; undo; repeatable runs |
| P-NT | **Non-technical user** | Low | Use a ready domain profile and change simple settings | Templates; plain words; forms, not code; safe defaults; clear approval prompts |
| P-DEV | **Module developer (open-source contributor)** | High | Write and publish a module (a tool, model adapter, or sandbox adapter) | Clear contract; local test kit; docs; permission manifest |
| P-ADM | **Self-hoster** | Medium-high | Run the harness on a home server or VPS | Simple install; offline mode; backups; private-network access only |

### 4.3 Example domain profiles (EXAMPLES ONLY; not a scope list)

| Example | Example field | What the profile might hold (illustrative) |
|---|---|---|
| "CAD + simulation" | Engineering | Local model for private design files; solver and CAD file tools; approval before overwriting a model file |
| "Scene fine-tuning" | Film and video | Timeline and preview tools; persona tuned for pacing and continuity; undo for every change |
| "Contract review" | Legal | Local model only (offline); document compare tool; no network; approval before any export |
| "Month-end close" | Accounting | Spreadsheet and ledger tools; strict deny on payments; audit log on |
| "Lesson planner" | Education | Curriculum documents as memory; persona for grade level; hosted model optional |
| "Field notes triage" | Agriculture / field work | Offline laptop profile; photo and note tools; sync later |
| "Lab protocol assistant" | Research / life sciences | Instrument file parsers; strict approvals; local model |
| "Support inbox" | Customer service | Classifier (router) for ticket type; reply drafting; human approval before send |

All rows are illustrative. None are researched product requirements.

**First domain profiles (Q6, Nov 29, 2026, 9:32 AM CT):** software development, research, and CAD and simulation. These are Zachary's own MVP profiles; they do not narrow the product scope.

## 5. Requirements

### 5.1 Modules (R-MOD)
- R-MOD-1 (P0): THE SYSTEM SHALL load each module through a declared contract that names its type, version, config schema, and required permissions.
- R-MOD-2 (P0): WHEN a user replaces a module with another module of the same type, THE SYSTEM SHALL keep the rest of the profile unchanged.
- R-MOD-3 (P0): IF a module's contract version is not compatible with the core, THEN THE SYSTEM SHALL refuse to load it and show the reason in plain words.
- R-MOD-4 (P1): WHEN a newer version of a module is available, THE SYSTEM SHALL show the change and SHALL not upgrade it without user action.
- R-MOD-6 (P0): THE SYSTEM SHALL install modules only from the owner (Zachary) or from local folders in the MVP and v1 (November Q4, Nov 29, 2026, 9:32 AM CT). Phase 3 Q4 is the product workspace. It is a different question.
- R-MOD-7 (P2): THE SYSTEM SHALL support a public module registry at the open-source launch, with trust verdicts from `TrustPort` (ADR-0009).
- R-MOD-5 (P1): THE SYSTEM SHALL provide a test kit that lets a module developer run a module's contract tests locally.

### 5.2 Models and routing (R-MDL)
- R-MDL-1 (P0): THE SYSTEM SHALL support local models served by Ollama and by llama.cpp. (Sources: https://ollama.com/ ; https://github.com/ggml-org/llama.cpp)
- R-MDL-2 (P0): THE SYSTEM SHALL support hosted APIs from OpenAI and Anthropic. (P1: Amazon Bedrock.)
- R-MDL-3 (P1): THE SYSTEM SHALL support small decision models (routers and classifiers), such as Convai's Laya, as a separate model type from chat models. (Laya returns typed answers with probabilities and does not generate text: https://huggingface.co/convaiinnovations/laya)
- R-MDL-4 (P0): WHEN a user picks a different model for a profile step in the UI, THE SYSTEM SHALL use the new model on the next run without a restart.
- R-MDL-5 (P1): WHEN a router module is enabled, THE SYSTEM SHALL record which model or tool the router chose and why, for each request.
- R-MDL-6 (P0): IF a hosted model is unreachable, THEN THE SYSTEM SHALL show an error and SHALL use a fallback model only when the profile names one.

### 5.3 Tools (R-TOOL)
- R-TOOL-1 (P0): WHEN a user adds or removes a tool in the UI, THE SYSTEM SHALL update the profile and SHALL show the tool's permissions before it is enabled.
- R-TOOL-2 (P1): THE SYSTEM SHALL connect to tools through the Model Context Protocol (MCP). (https://modelcontextprotocol.io/) [ADR-0001 ACCEPTED; Rust SDK `rmcp`: https://github.com/modelcontextprotocol/rust-sdk]
- R-TOOL-3 (P0): THE SYSTEM SHALL treat all tool output as data and SHALL not follow instructions found in tool output.

### 5.4 Prompts and personas (R-PRM)
- R-PRM-1 (P0): WHEN a user edits a prompt or persona, THE SYSTEM SHALL save it as part of a new profile version.
- R-PRM-2 (P1): THE SYSTEM SHALL let a user preview a prompt with its variables filled in before saving.

### 5.5 Visual workflows (R-WF)
- R-WF-1 (P1): THE SYSTEM SHALL let a user build a workflow as a graph of steps in the UI.
- R-WF-2 (P1): THE SYSTEM SHALL let a workflow step be an agent loop that chooses its own sub-steps. [ADR-0004 ACCEPTED.]
- R-WF-3 (P0): WHEN a workflow is changed in the UI, THE SYSTEM SHALL write the same change to the profile file that code users edit.
- R-WF-4 (P1): WHILE a workflow runs, THE SYSTEM SHALL show the current step and SHALL let the user pause or stop it.

### 5.6 Memory (R-MEM)
- R-MEM-1 (P0): THE SYSTEM SHALL let each profile choose its memory settings: none, session only, or long-term.
- R-MEM-2 (P1): THE SYSTEM SHALL let a user view, export, and delete stored memory for a profile.
- **Agent design, ACCEPTED (2026-12-05, phase 3 Q10, Zachary):** The snapshot is a temporary hold, not profile memory. Owner export does not include the snapshot.
- R-MEM-3 (P0): THE SYSTEM SHALL keep each profile's memory separate by default. (Q5, Zachary, Nov 29, 2026, 8:47 AM CT.)
- R-MEM-4 (P1): WHEN a user opts in to share memory between two or more profiles, THE SYSTEM SHALL share only the memory scopes the user selects, SHALL show the sharing in each profile's settings and diff, and SHALL log it.
- R-MEM-5 (P1): WHEN a user turns off memory sharing, THE SYSTEM SHALL stop new sharing at once and SHALL ask whether to keep or remove copies already shared.
- **Update (2026-11-29):** Zachary chose the stronger rule (6:14 PM CT). Turning sharing off ends the other profile's live read of the shared scope at once. "Keep" covers only copies already written before the turn-off. New writes are not shared.
- **Update (2026-11-29):** Zachary set the kept-copy rule (6:29 PM CT and 8:20 PM CT). On Keep, the other profile gets a static copy in its own store, made at the turn-off instant. The copy becomes that profile's own data. It stays after the share ends. Export of that profile includes it. The source profile's delete does not remove it.
- **Update (2026-11-30):** Zachary chose fail closed, "pause at start" (9:00 AM CT). The turn-off instant is the moment the owner starts turn-off. At that instant the other profile's live read ends. The read is paused. The system makes no copy yet. While pending, the UI asks Keep or Delete and the other profile has no live read. On Keep, the system takes the static copy as of the turn-off instant. A source write after that instant never enters the copy. That includes a write during pending. On Delete, the system makes no copy and sharing ends. On Cancel, sharing returns to the state from before the turn-off instant, the live read is restored, the system makes no copy, and the system writes an audit row. If the owner does not answer, the share stays paused and pending across restarts. The system makes no copy and does not choose Delete. The UI asks again at the next open. The system writes an audit row for each state change.
- **Update (2026-11-30):** Dev Tech Lead (an agent) mapped "Go with best practices" to the two recommended options (ADR-0011). This update replaces the 9:00 AM CT update above where the two disagree. At turn-off start the system takes an owner-only hidden snapshot. Other profiles cannot read it. Cancel restores sharing from the live source and discards the snapshot. Keep hands over the snapshot. Delete purges the snapshot and ends the share. The source profile's own rows stay unchanged. No answer keeps the snapshot paused across restarts. The system does not choose Delete. Each step writes an audit row. **Update (2026-12-05, phase 3 Q9, Zachary):** the dialog labels are "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". "Decide later" is Esc or close. Outcomes stay the same. There is no second confirm. The earlier PROPOSED Keep sentence is not the test string. That sentence was: "This step is irreversible. {receiving profile name} receives this static copy. Rows you edited after turn-off keep their old text. Only a delete removes a row from this copy."
- **Update (2026-11-30, 12:55 PM CT):** Own words: "Go with best practices". Dev Tech Lead (an agent) mapped that reply to the two recommended options. Those options are a hidden snapshot that only the owner can see, and this pending rule: a delete also removes the row from the snapshot, but an edit does not. Keep hands over values as of the turn-off instant, except rows the owner deleted. This line replaces the update above where the two disagree.
- **Agent design, ACCEPTED (2026-12-05, phase 3 Q10, Zachary):** The card did not ask about these rules. Zachary accepts the list. The same list is in ADR-0011 and in `../design/data-and-memory.md`.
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

### 5.7 Safety and approvals (R-SAFE)
- R-SAFE-1 (P0): THE SYSTEM SHALL let each profile set a rule per tool action: allow, ask, or deny.
- R-SAFE-2 (P0): WHEN an action has the rule "ask", THE SYSTEM SHALL pause and show the user the exact action and its inputs before it runs.
- R-SAFE-3 (P0): IF a module asks for a permission that its manifest does not declare, THEN THE SYSTEM SHALL block the request and log it.
- R-SAFE-4 (P0): THE SYSTEM SHALL keep an audit log of approvals, denials, and blocked requests.
- R-SAFE-5 (P0): THE SYSTEM SHALL store secrets outside profile files and SHALL refer to them by name only.
- R-SAFE-6 (P1): THE SYSTEM SHALL run third-party modules through a `SandboxPort` adapter: WASM (Wasmtime) by default, and a container (Podman or Docker) WHEN the module needs native code, a GPU, or Python. [ADR-0005 amended by ADR-0008, ACCEPTED.]
- R-SAFE-7 (P1): THE SYSTEM SHALL check every permission grant against the module's manifest and the user's approval before any sandbox adapter applies it, for every adapter.
- R-SAFE-8 (P1): WHEN a user changes a profile's default sandbox adapter, THE SYSTEM SHALL allow only adapters that the module's manifest supports and SHALL show the change in the profile diff.
- R-SAFE-11 (P1): WHEN a user sets a sandbox override that is weaker than a module's stated minimum, THE SYSTEM SHALL show a warning that names exactly the extra access the module could reach (for example specific folders, network, system calls, devices, or secrets) and SHALL require explicit confirmation. (Q21, Zachary, Nov 29, 2026, 8:47 AM CT.)
- R-SAFE-12 (P1): THE SYSTEM SHALL apply a weaker-than-minimum override to one module in one profile only, SHALL log who set it and when, and SHALL let the user revoke it at any time.
- R-SAFE-13 (P1): WHILE a weaker-than-minimum override is active, THE SYSTEM SHALL show it in the module's status and in the profile's safety summary.
- R-SAFE-14 (P0): THE SYSTEM SHALL keep enforcing the module's permission list in the core even when a weaker sandbox override is active.
- R-SAFE-15 (P1): THE SYSTEM SHALL get a trust verdict from the active verifier through `TrustPort` before it loads any plug-in, and SHALL log each verdict (plug-in, hash, signer, tier, time, verifier). (ADR-0009.)
- R-SAFE-16 (P1): THE SYSTEM SHALL ship a built-in verifier that accepts the project key or the owner's local key, and SHALL store the owner's local key in the OS keychain.
- R-SAFE-17 (P1): THE SYSTEM SHALL work offline for all trust checks done by the built-in verifier.
- R-SAFE-18 (P1): WHEN the owner revokes a key, signer, or plug-in, THE SYSTEM SHALL refuse to load the affected plug-ins from that moment and SHALL log the revocation. **Update (2026-12-05, phase 3 Q12, Zachary):** revoke also denies new calls, cancels running calls, and stops the module. One audit row records that revoke. This update is stronger than "next load" alone. The original sentence stays.
- R-SAFE-19 (P1): WHEN the owner switches the active verifier, THE SYSTEM SHALL show the current and new verifier and the effect, SHALL require explicit confirmation, and SHALL log the switch.
- R-SAFE-20 (P1): IF a verifier change, config change, or revocation would lower trust protection, THEN THE SYSTEM SHALL show a warning that names the change and SHALL require owner confirmation; it SHALL NOT lower protection silently.
- R-SAFE-21 (P1): THE SYSTEM SHALL install a new verifier plug-in only if the currently active verifier gives it a top-tier verdict.
- R-AUTH-1 (P0): THE SYSTEM SHALL have a single owner and no user accounts or roles in the MVP. (Q7, Nov 29, 2026, 8:51 AM CT.)
- R-AUTH-2 (P0): THE SYSTEM SHALL keep an owner identifier in stored data (profiles, memory, audit log) so that multi-user support can be added later without a data migration rewrite. [Design room only; no multi-user feature.]
- R-SAFE-9 (P1): IF a sandbox adapter plug-in is not in the highest trust tier, THEN THE SYSTEM SHALL refuse to load it and show the reason.
- R-SAFE-10 (P2): THE SYSTEM SHALL let a technical user add a custom sandbox adapter (for example Firecracker or gVisor) as a plug-in that implements `SandboxPort`.

### 5.8 Profiles and versions (R-PROF)
- R-PROF-1 (P0): WHEN a user saves a profile, THE SYSTEM SHALL create a new version with a timestamp and an optional note.
- R-PROF-2 (P0): THE SYSTEM SHALL show the differences between two versions of a profile in plain words.
- R-PROF-3 (P0): WHEN a user rolls back to an earlier version, THE SYSTEM SHALL restore that version as a new version and SHALL keep the history.
- R-PROF-4 (P0): THE SYSTEM SHALL let a user copy a profile to start a new one.
- R-PROF-5 (P1): THE SYSTEM SHALL export a profile as a file that contains no secrets, and SHALL import such a file.
- R-PROF-6 (P1): THE SYSTEM SHALL pin the exact module versions that each profile version uses. [ADR-0002 ACCEPTED: profile file + lockfile.]
- R-PROF-7 (P1): THE SYSTEM SHALL ship starter domain-profile templates from several different industries. First templates (Q6): software development, research, CAD and simulation. (Other examples only: "scene fine-tuning", "contract review".)
- R-PROF-8 (P0): THE SYSTEM SHALL contain no industry-specific logic in the core; domain behavior SHALL come only from profiles and modules.

### 5.9 UI modes (R-UI)
- R-UI-1 (P0): THE SYSTEM SHALL offer a simple mode with forms and templates for non-technical users.
- R-UI-2 (P1): THE SYSTEM SHALL offer an advanced mode with the workflow graph and full module settings.
- R-UI-4 (P0): THE SYSTEM SHALL implement the UI in Rust (Leptos CSR in a Tauri shell, ADR-0007, ADR-0010) and SHALL reach the core only through the typed `UiPort` API (ADR-0006).
- R-UI-5 (P1): THE SYSTEM SHALL ship as a desktop app (Tauri wrapper around the Rust UI) and as a browser UI on localhost. (Q2, Zachary, Nov 29, 2026, 8:47 AM CT.)
- R-UI-3 (P0): THE SYSTEM SHALL use plain-language labels and SHALL explain each setting in one sentence.

### 5.10 Non-functional (R-NFR)
- R-NFR-1 (P0): THE SYSTEM SHALL run fully on one computer with local models and no internet connection.
- R-OFF-1 (P0): WHEN a profile uses only local models and local modules, THE SYSTEM SHALL start, run, save versions, and use memory with no network connection. (Q3, Zachary, Nov 29, 2026, 8:47 AM CT: offline is required.)
- R-OFF-2 (P0): THE SYSTEM SHALL not require a network connection to install modules from local files, open the UI, or check licenses or accounts.
- R-OFF-3 (P0): WHILE the network is unavailable, THE SYSTEM SHALL mark each hosted-API module in the profile as "offline", SHALL tell the user in plain words which steps cannot run, and SHALL keep all local steps working.
- R-OFF-4 (P0): IF a step needs a hosted-API module while offline, THEN THE SYSTEM SHALL use the profile's named local fallback if one exists, or SHALL pause the step with a clear message; it SHALL NOT fail silently.
- R-OFF-5 (P1): THE SYSTEM SHALL let a user mark a profile "offline only"; WHILE a profile is offline only, THE SYSTEM SHALL block all network access by its modules.
- R-OFF-6 (P1): THE SYSTEM SHALL show the profile's offline readiness (which modules need the network) before a run.
- R-NFR-2 (P0): THE SYSTEM SHALL listen only on localhost by default.
- R-NFR-3 (P0): THE SYSTEM SHALL run on a CPU-only computer with 16 GB of RAM (Q8, Nov 29, 2026, 9:32 AM CT). A GPU SHALL be optional; WHEN a GPU is present, THE SYSTEM SHALL be able to use it through model servers or GPU-capable modules.
- R-NFR-8 (P0): THE SYSTEM SHALL build with stable Rust only, at a pinned minimum supported Rust version (MSRV) that is raised only by a reviewed change (Q16).
- R-NFR-4 (P1): THE SYSTEM SHALL install on a self-hosted server with one documented command. **Update (2026-12-05, phase 3 Q20, Zachary):** that command starts the core binary on loopback. A container runtime is not required. An optional Compose file may come later. It binds `127.0.0.1` only. The earlier PROPOSED text was Docker Compose. That text is not the required command.
- R-NFR-6 (P0): THE SYSTEM SHALL implement the core, built-in modules, and model clients in Rust (ADR-0003). Python SHALL run only as an isolated out-of-process sidecar module where no practical Rust path exists.
- R-NFR-7 (P0): IF a Python sidecar is used, THEN THE SYSTEM SHALL run it in its own container under the module protocols and the permission list (ADR-0001, ADR-0005, ADR-0016). Tool modules use MCP. Other module types use JSON-RPC 2.0 over stdio.
- R-NFR-5 (P1): THE SYSTEM SHALL meet WCAG 2.2 level AA for the simple mode UI. (https://www.w3.org/TR/WCAG22/) [PROPOSED target.]

## 6. Success metrics (all PROPOSED; none measured)

| ID | Metric | PROPOSED target | How to measure |
|---|---|---|---|
| M1 | Zachary uses it for real work | 3 or more active profiles in daily use within 30 days of MVP | Profile usage log |
| M2 | Module swap effort (code) | Replace a model provider module with no change to other modules | Contract test passes after swap |
| M3 | Module swap effort (UI) | Non-technical tester swaps a model and a tool in under 5 minutes with no help | Moderated test, 3 testers |
| M4 | Profile reproducibility | Same profile version + same inputs + same pinned modules gives the same tool calls in the test-only fake-model mode (phase 3 Q26) | Test-only replay. Product record and replay wait for an ADR. |
| M5 | Safety | 0 actions run without approval when the rule is "ask" | Audit log check + tests |
| M6 | Rollback | Any profile version restores in one action | UI test |
| M7 | Open-source readiness | A new contributor builds a working tool module from the docs alone | Contributor trial |

## 7. Release slices (PROPOSED; scope depends on Q1)

- **Spikes before MVP build** (Q19, Nov 29, 2026, 9:32 AM CT): short time boxes; each spike writes a result either way, pass or fail, in its change folder:
  - **S1 Laya in Rust (November Q15, decided):** run Laya with `candle`; if that fails, ONNX via `ort`; if both fail, Python sidecar in its own container. Pass check: same answers as the Python package on a fixed test set. **Update (2026-12-05, phase 3 Q27, Zachary):** the next spike is S1b. It compares `laya` 0.5.7 in Python with the Rust Candle output. It uses the same pinned revision and weights as S1. The question set and the tolerance are written before the run. The run is in a container. The network is off after one fetch. There is no product sidecar. This PRD line does not start S1b. The tolerance number is not in the decision.
  - **S2 Rust UI (ADR-0007):** Leptos vs Dioxus on profile editor + 3-node graph + diff view. Spike S2b measured the graph and the diff. ADR-0010 accepts Option A (Leptos CSR in a Tauri shell) on 2026-12-04.
  - **S3 Sandbox tiers (ADR-0008, accepted):** `SandboxPort` trait sketch; one WASM module (Wasmtime) and one container module (Podman and Docker) enforcing the same manifest; core-side permission check; first escape tests.
- **MVP (P0):** First domain profiles: software development, research, CAD and simulation. One user (Zachary); single owner, no accounts or roles (R-AUTH-1). Localhost. Fully offline with local models (R-OFF-1 to R-OFF-4). Model providers (Ollama, llama.cpp, OpenAI, Anthropic). Tools with allow/ask/deny. Prompts and personas. Profiles with versions, diff, rollback, copy. Simple mode UI. Session and long-term memory. Phase 3 Q16 (Zachary, 2026-12-05): knowledge-base retrieval is in the first release. This PRD has no requirement id for that retrieval. This line does not invent one. "First release" does not say P0 or P1.
- **v1 (P1):** Visual workflow graph with agent-loop steps. Router/classifier models (Laya via the S1 result). MCP tools. Module pinning. Sandbox for third-party modules (WASM default, container adapters, per-profile override; ADR-0008). Export/import. Starter templates. Self-hosted install.
- **Open-source launch (P2):** Contributor docs, module test kit, license (decided: Apache-2.0 OR MIT dual; the license line is not legal advice), trademark knockout search only (phase 3 Q2; no lawyer clearance), reserve crate names `meldi` and `meldilorn` when the repo goes public (phase 3 Q1), Dev Security PASS, and Zachary's explicit OK.

## 8. Dependencies and open items
- ADR-0001 to ADR-0009 ACCEPTED (2026-11-29): includes ADR-0006 microkernel + hexagonal, ADR-0007 Rust UI, and ADR-0009 trust verification.
- ADR-0008 sandbox backends ACCEPTED (2026-11-29; amends ADR-0005).
- ADR-0011 hidden snapshot ACCEPTED (2026-11-30). The agent design list is ACCEPTED (2026-12-05, phase 3 Q10). ADR-0010 ACCEPTED (2026-12-04): Option A, Leptos CSR in a Tauri shell.
- ADR-0012 to ADR-0017 ACCEPTED (2026-12-05).
- November questions Q1 to Q23 in `../open-questions.md` are closed. Phase 3 Q1 to Q28 use the answer labels in that file and in `../design/phase3-build-plan.md`. The labels are selected option (team pick), selected option (not the team pick), own words, and team detail. Those two lists use the same digits for different questions. Read the set name.
