# Roadmap: AGInt and Meldilorn integration

This roadmap is a plan for future work. No building starts until the owner gives the command (ADR-0025, D6).

This file is the same in both repos:

- AGInt: [docs/integration/01-roadmap.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/01-roadmap.md)
- Meldilorn: [docs/integration/01-roadmap.md](https://github.com/Springerstine/Meldilorn/blob/main/docs/integration/01-roadmap.md)

Decisions are in [ADR-0025](ADR-0025-meldilorn-backend.md). Owners are roles. Each phase ends with its exit criteria met and recorded.

## Overview

| Phase | Goal | Main owner |
|---|---|---|
| 0 | Freeze the contracts | Architecture review |
| 1 | Chat slice through the daemon | Dev AI Harness review |
| 2 | Layout A shell from module manifests | Design review |
| 3 | Projects module | Dev Data review |
| 4 | Simulation panes | Architecture review |
| 5 | Cleanup and gates | Security review |

## Phase 0: Freeze

Goal: lock the contracts before any code.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 0.1 | Record all decisions | Architecture review | ADR-0025 has status Accepted and lists D1 to D7. |
| 0.2 | Freeze `meldi-module.json` v1 | Architecture review | The manifest spec uses only the panel ids `rail`, `channels`, `chat`, `composer`, `board`, `issue-panel`, `cmdk` and `sim-pane`. A schema check accepts the example manifests. |
| 0.3 | Freeze the `/v1` API contract | Architecture review | The daemon API spec lists every route, event, error and version rule. |
| 0.4 | Align panel names with the mockups | Design review | Each panel id in the manifest spec maps to one mockup panel. |
| 0.5 | Choose the SQLite engine details and the Projects schema | Dev Data review | The Projects spec has a schema that Dev Data review signed off. |
| 0.6 | Plan the PQ gaps | Security review | A written plan covers the hybrid certificate signature (LM-2) and the render stream framing. |
| 0.7 | Set the performance budget | Performance review | A written budget gives the maximum chunk size, the FPS target and the chat first-token latency target. |

Exit criteria: ADR accepted, manifest v1 frozen, API contract frozen, and sign-off from Design review and Dev Data review.

## Phase 1: Chat slice

Goal: chat runs through Meldilorn over PQ TLS 1.3.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 1.1 | Start the loopback listener with the daemon | Architecture review | The daemon serves `GET /health` on `127.0.0.1` over PQ TLS 1.3. |
| 1.2 | Add `POST /v1/channels/{id}/messages:stream` with SSE | Dev AI Harness review | A client receives `message_start`, `token_delta` and `message_done` events in order. |
| 1.3 | Add message trees for edit, branch and regenerate | Dev AI Harness review | An edit creates a sibling branch. The old branch stays readable. |
| 1.4 | Add the Tauri PQ bridge | Architecture review | The bridge pins the daemon certificate, sends the bearer token and rejects a wrong pin. |
| 1.5 | Wire the chat UI to the bridge | Design review | Chat streams, edits, branches and regenerates through Meldilorn. |
| 1.6 | Stop the AGInt chat path and the Python classifier | Architecture review | A network capture shows zero calls to port 18081 during chat. |
| 1.7 | Check PQ on the chat path | Security review | A connection that does not negotiate `X25519MLKEM768` fails. |

Exit criteria: chat streams, edits, branches and regenerates through Meldilorn over PQ TLS 1.3, with zero calls to port 18081.

## Phase 2: Layout A shell

Goal: the Discord-style shell renders from module manifests.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 2.1 | Parse `rail`, `channels`, `panels` and `pane_types` from manifests | Architecture review | `GET /v1/modules` returns the UI metadata for each installed module. |
| 2.2 | Build the `rail` panel | Design review | The rail is 72 px wide and shows one icon for each module. |
| 2.3 | Build the `channels` panel | Design review | The column is 240 px wide, shows the channels of the selected module and can collapse. |
| 2.4 | Add the General chat and Math research modules | Dev AI Harness review | Both modules appear in the rail with their channels. |
| 2.5 | Keep the module contract tests green | Architecture review | The `ModuleContract` tests pass with the new metadata. |
| 2.6 | Check accessibility | Design review | Keyboard focus reaches every rail icon and channel. Each focus ring is visible. |

Exit criteria: the rail and channels render from manifests, and the `ModuleContract` tests pass.

## Phase 3: Projects module

Goal: an in-house project management module with local storage.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 3.1 | Create the `projects` module and its SQLite database | Dev Data review | The database is created locally, with WAL mode and versioned migrations. |
| 3.2 | Add issues, projects and cycles | Dev Data review | Create, read, update and delete work offline and persist after a restart. |
| 3.3 | Build the `board` panel with list and board views | Design review | The user can switch between list and board views. Both show the same data. |
| 3.4 | Build the `issue-panel` | Design review | Selecting an issue opens its details in the side panel. |
| 3.5 | Add keyboard controls and the `cmdk` palette | Design review | Every main action works from the keyboard. The palette opens with Cmd K or Ctrl K. |
| 3.6 | Check for outside calls | Security review | A network capture shows no calls outside the local machine, except optional hosted models behind the PQ gate. |

Exit criteria: offline create, read, update and delete for issues, projects and cycles persist locally, with zero external network calls.

## Phase 4: Simulation panes

Goal: simulations open as in-app tabs or split panes.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 4.1 | Build the pane layout tree | Architecture review | A pane can open as a tab or a split, and can split, maximize and close. |
| 4.2 | Add the FD 3 render channel and buffer in `module_host.rs` | Architecture review | Render data does not block control messages on stdio. |
| 4.3 | Build the WebGL2 scene pane | Design review | A scene stream renders in `sim-pane`. Orbit and zoom work locally. |
| 4.4 | Build the frame fallback | Design review | A module that sends frames renders them on a canvas. |
| 4.5 | Enforce backpressure | Performance review | Frame mode drops the oldest frames in a bounded buffer. Scene mode pauses when the pane sends no credit. Memory stays bounded. |
| 4.6 | Enforce the content rules | Security review | The pane never renders module-supplied HTML, CSS or JS. The CSP blocks inline script. |
| 4.7 | Handle crashes | Architecture review | A container crash shows an error in its pane only. Chat keeps working. |
| 4.8 | Measure PQ overhead on render streams | Performance review | The measured FPS and latency are recorded against the Phase 0 budget. |

Exit criteria: a simulation opens beside chat, splits and closes cleanly, enforces backpressure and CSP, and survives a crash.

## Phase 5: Cleanup and gates

Goal: one backend, with all gates passed.

| Slice | Work | Owner | Acceptance criteria |
|---|---|---|---|
| 5.1 | Remove the retired AGInt Node backend and Python classifier | Architecture review | The AGInt repo has no Node handoff server and no classifier on port 18081. |
| 5.2 | Move the model picker, harness and memory features that remain in use | Dev AI Harness review | Each moved feature works through Meldilorn. |
| 5.3 | Audit licences and PQ use | Security review | npm and Rust licence checks pass. Every network path uses PQ. The LM-2 signature gap is closed or has an approved plan. |
| 5.4 | Run the performance gate | Performance review | FPS and latency meet the Phase 0 budget. |
| 5.5 | Run the architecture gate | Architecture review | The built system matches ADR-0025. |

Exit criteria: one backend is active, and the architecture, security and performance gates pass.

## Related documents

- [ADR-0025](ADR-0025-meldilorn-backend.md)
- [AGInt integration index](https://github.com/Springerstine/AGInt/blob/main/docs/integration/README.md)
- [Meldilorn integration index](https://github.com/Springerstine/Meldilorn/blob/main/docs/integration/README.md)
