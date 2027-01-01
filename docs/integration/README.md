# AGInt and Meldilorn integration documents

This folder holds the plan for a future integration. Meldilorn becomes the local backend for AGInt. The documents are for future work only. No building starts until the owner gives the command.

The same plan is in the AGInt repo: [Springerstine/AGInt docs/integration](https://github.com/Springerstine/AGInt/blob/main/docs/integration/README.md).

## Documents

| Document | Content |
|---|---|
| [ADR-0025-meldilorn-backend.md](ADR-0025-meldilorn-backend.md) | Accepted decision record with decisions D1 to D7 |
| [01-roadmap.md](01-roadmap.md) | Phases 0 to 5, slices, acceptance criteria and owners |
| [02-daemon-api-spec.md](02-daemon-api-spec.md) | `/v1` routes, SSE chat streaming, modules endpoint, render channel, authentication, versioning and errors |
| [03-module-manifest-spec.md](03-module-manifest-spec.md) | `meldi-module.json` v1 schema with panel ids and pane types |
| [04-projects-module-spec.md](04-projects-module-spec.md) | Projects entities, views, keyboard model and local SQLite |
| [05-simulation-pane-spec.md](05-simulation-pane-spec.md) | Pane model, render streaming, backpressure, CSP and crash handling |

## AGInt documents

| Document | Link |
|---|---|
| Index | [README.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/README.md) |
| Product vision | [00-product-vision.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/00-product-vision.md) |
| ADR-0025 (same text) | [ADR-0025-meldilorn-backend.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/ADR-0025-meldilorn-backend.md) |
| Roadmap (same text) | [01-roadmap.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/01-roadmap.md) |
| Client spec | [02-client-spec.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/02-client-spec.md) |
| UI/UX | [03-ui-ux.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/03-ui-ux.md) |
| UI/UX skill additions | [agint-ui-ux-SKILL-additions.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/agint-ui-ux-SKILL-additions.md) |
| Mockups | [mockups/](https://github.com/Springerstine/AGInt/tree/main/docs/integration/mockups) |

## Decisions

| Id | Date and time (ET) | Decision |
|---|---|---|
| D1 | 2027-01-01, 11:04 AM | Option A. Meldilorn runs as a local daemon. AGInt is a React UI in a Tauri shell with a thin Rust PQ bridge. |
| D2 | 2027-01-01, 11:00 AM | PQ TLS 1.3 on all loopback traffic, including render streams. |
| D3 | 2027-01-01, 11:00 AM | Embedded local SQLite for each module. Dev Data review sets the details. |
| D4 | 2027-01-01, 11:00 AM | Simulation panes behave like the Grok Build terminal pane. |
| D5 | 2027-01-01, 10:54 AM | The public [Springerstine/AGInt](https://github.com/Springerstine/AGInt) is the working repo. |
| D6 | 2027-01-01, 11:00 AM | No building now. |
| D7 | 2027-01-01, 11:02 AM | Layout A. |

## Markers

- [UNVERIFIED] marks a fact or proposal that no one has checked yet.
