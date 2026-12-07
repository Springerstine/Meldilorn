# UI/UX Spec

- RFC ID: RFC-0005
- Owner: Dev Design. Reviewers: Dev AI Harness, Dev Security.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-11-29.
- Related: ADR-0004, ADR-0006, ADR-0007. PRD R-UI-1 to R-UI-5, R-NFR-5. Q2, Q14, Q23.

## 1. Summary

The UI is a Rust adapter behind `UiPort`. Simple mode uses forms and templates. Advanced mode adds the graph and full settings. The same UI runs in a localhost browser and in a desktop shell. Spike S2 compares Leptos and Dioxus. This doc does not pick the winner.

## 2. Context and problem

Non-technical users and the owner must change the same profile (PRD G2). Labels must be plain (PRD R-UI-3). The UI must not talk to models, files, or secrets except through `UiPort` (PRD R-UI-4).

## 3. Goals and non-goals

- Goals: simple mode for the MVP. A desktop shell and a localhost browser (PRD R-UI-5). Clear offline and safety states.
- Non-goals: no TypeScript UI unless a later ADR says so. No phone app in the MVP (PRD NG3). A phone view for approvals is P2. This doc does not make the framework pick. ADR-0010 does.

## 4. Proposed design

### 4.1 Stack

- Framework: Leptos CSR (https://leptos.dev/). ADR-0010 accepts Option A, Leptos CSR in a Tauri shell (2026-12-04). See ADR-0007.
- Desktop: a Tauri wrapper (https://v2.tauri.app/). ADR-0010 closes Q23. Dioxus desktop was not built.
- The UI process or the page calls only `UiPort`.

### 4.2 Modes

- **Simple mode (P0, R-UI-1).** Forms, templates, and one-sentence help (R-UI-3). No graph on the first screen.
- **Advanced mode (P1, R-UI-2).** Workflow graph, full module settings, and text diff.

### 4.3 Screens

| Screen | Mode | What the user can do |
|---|---|---|
| Profile list | Simple | Open, copy, or start from a template. |
| Profile editor | Simple | Change name, model, tools, memory mode, and offline flag. |
| Model picker | Simple | Pick a local or hosted model. Hosted rows show offline when the network is down. |
| Tool catalog | Simple | Add or remove a tool. The screen shows permissions before enable (PRD R-TOOL-1). |
| Prompt and persona | Simple | Edit text. Save creates a version. |
| Approval inbox | Simple | See the action and the inputs. Allow or deny. |
| Version history | Simple | See notes, plain diff, and rollback. |
| Template gallery | Simple | Start from software development, research, or CAD and simulation (Q6). |
| Workflow canvas | Advanced | Edit the graph. A node can be an agent loop (PRD R-WF-1, R-WF-2). |
| Memory settings | Simple | None, session, or long-term. Sharing is an extra confirm step. |
| Policy editor | Simple | Set allow, ask, or deny per tool action. |
| Safety summary | Simple | Show sandbox overrides and memory shares that are active. |

### 4.4 Words

Each control has a plain label and one sentence of help (PRD R-UI-3). The simple UI does not say "Git", "lockfile", "WASM", or "port". The advanced UI may show those words with the same one-sentence help.

Examples of labels:

- "Save a version" instead of "commit".
- "This step needs the network" instead of "hosted endpoint unavailable".
- "Ask me first" instead of "approval gate".

### 4.5 Offline marks

- A hosted module shows an offline badge when the network is down (PRD R-OFF-3).
- Before a run, a readiness panel lists modules that need the network (PRD R-OFF-6, P1).
- An "offline only" switch blocks module network access (PRD R-OFF-5, P1).

### 4.6 Safety dialogs

- An ask-rule dialog shows the exact action and the inputs (PRD R-SAFE-2).
- A weaker sandbox override names the extra access, asks for a confirm, and shows a revoke control (PRD R-SAFE-11 to R-SAFE-13).
- A verifier switch names the current verifier and the new one (PRD R-SAFE-19).

### 4.7 Accessibility

The simple mode target is WCAG 2.2 level AA (https://www.w3.org/TR/WCAG22/). The target is PROPOSED (PRD R-NFR-5). Spike S2 does not claim an audit. The product test plan must include keyboard use and visible labels before that claim.

### 4.8 Errors

The UI shows the core's plain-language reason. It does not replace a trust reject or a policy deny with a generic "something went wrong".

## 5. Alternatives considered

- A TypeScript UI as the default. ADR-0007 did not pick it. It remains a possible replacement behind `UiPort` if the Rust UI spike fails.
- Two different UIs for desktop and browser. Q2 asks for one Rust UI in both places.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-UI-1 | Simple mode renders the profile list and the editor without a graph canvas. |
| R-UI-2 | Advanced mode renders a graph fixture. |
| R-UI-3 | Each simple-mode control has a label and a help string of one sentence. |
| R-UI-4 | A UI-crate dependency test fails if the UI crate depends on a model client or a file-store crate. It may depend only on the `UiPort` types. |
| R-UI-5 | One build target serves localhost. One desktop shell starts with the network blocked and still opens the profile list. |
| R-NFR-5 | PROPOSED: keyboard walk of simple mode, plus an automated check of names and contrast. Not a claim of AA until that test exists. |
| R-TOOL-1 | The tool enable control shows the permission list before the test can confirm. |
| R-OFF-3 | The offline badge is present on a hosted model row in the offline fixture. |
| R-SAFE-2 | The approval view contains the action name and the input fields from the fixture. |
| R-SAFE-11 | The override dialog text includes the extra path from the fixture. |

## 7. Rollout and migration

MVP ships simple mode. Advanced mode is P1. Spike S2 builds only a tiny shared screen so the team can compare frameworks. It is not the product UI.

## 8. Risks and open questions

- The graph editor may not exist for the chosen framework (ADR-0007 cons).
- Q23 in the November question list is closed. ADR-0010 picks the Tauri shell. Phase 3 Q23 is a different question. It is the save conflict dialog. See `phase3-build-plan.md`.
- WCAG AA is a target, not a measured result.

## 9. Architecture lesson

The UI is a client of the core, not a second core. If the framework choice is wrong, replace the adapter. Do not spread UI calls through the kernel.
