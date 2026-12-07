# ADR-0007: UI stack

- Status: ACCEPTED (2026-11-29, date only)
- Date: 2026-11-29 (date only)
- Owner: Dev Design. Reviewers: Dev Architect, Dev AI Harness.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Rust UI, Leptos or Dioxus. Final pick between the two after a short spike.** Picked Nov 29, 2026, 8:38 AM CT. Resolves open question Q14.
- **Update (2026-11-29):** See the Update (2026-11-29) under Zachary's pick. That note defers the Leptos vs Dioxus pick to spike S2b.
- **Update (2026-12-04):** ADR-0010 accepts the Leptos vs Dioxus pick. The pick is Option A, Leptos CSR in a Tauri shell.
- Related: ADR-0003 (Rust default), ADR-0006 (the UI is an adapter behind `UiPort`).

## Context and problem

ADR-0003 made Rust the default language, and Zachary asked to "write as much as possible in Rust" (Nov 29, 8:28 AM CT). The UI is the second-largest part of the product. It must serve a simple mode (forms) and an advanced mode (a visual workflow graph).

## Options

### Option A: TypeScript web UI
**Plain summary:** A browser app in TypeScript, served by the Rust core.
- Pros: Largest ecosystem of UI parts and node-graph editors [UNVERIFIED: not measured]. Many contributors.
- Cons: A second language. Types must be copied or generated across the API.

### Option B: Leptos (Rust, compiled to WebAssembly)
**Plain summary:** A full-stack Rust web framework with fine-grained reactivity. Source: https://leptos.dev/ ; https://github.com/leptos-rs/leptos (crate 0.8.23, crates.io, Nov 29, 2026).
- Pros: One language end to end. The UI can share Rust types with the core.
- Cons: Smaller ecosystem. A visual graph editor may need to be built or wrapped.

### Option C: Dioxus (Rust; web, desktop, mobile)
**Plain summary:** A Rust UI framework that targets web, desktop, and mobile from one codebase. Source: https://dioxuslabs.com/ ; https://github.com/DioxusLabs/dioxus (crate 0.7.10).
- Pros: One language. A path to desktop and mobile without a second UI.
- Cons: Smaller ecosystem. Same graph-editor gap as Leptos.

### Option D: Tauri (option only, not a UI framework)
**Plain summary:** A desktop shell that renders a web UI in the system webview, with a Rust backend. Source: https://v2.tauri.app/ ; https://github.com/tauri-apps/tauri (crate 2.13.0).
- Note: Tauri hosts the Rust UI as the desktop app. **Q2 resolved (Zachary, Nov 29, 2026, 8:47 AM CT): desktop app too, as a Tauri wrapper around the Rust UI.** Tauri does not replace B or C; it wraps the chosen one.

## Decision outcome

**Rust UI.** Pick Leptos or Dioxus after a short spike (S2 in the PRD release slices). ADR-0010 (ACCEPTED 2026-12-04) picks Leptos CSR in a Tauri shell.

**Update (2026-11-29):** **Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both."

**Spike S2 (time box PROPOSED: 3 working days):** The list below is the original plan. **Update (2026-11-29):** that plan is superseded for the framework pick.
1. Find a node-graph editor for each framework, or a plan to build a small one. Check license and upkeep.
2. Build the same screen in both: profile editor form + a 3-node workflow graph + a version diff view.
3. Compare: build effort, accessibility (keyboard, screen reader; WCAG 2.2 AA target, PROPOSED), bundle size, hot-reload speed, and fit with the core's typed API.
4. Record the result and the final pick as an update to this ADR.
- Do not claim numbers before the spike.

**Update (2026-11-29):** Spike S2b builds the graph view, the diff view, and the accessibility check. **Selected option (team-pick status not recorded).** The card text is "Keep the accessibility check in the graph and diff test." The card was answered at 5:33:09 PM CST on Nov 29, 2026. The framework pick stayed pending until that test.

**Update (2026-12-04, date only):** ADR-0010 accepts the Leptos vs Dioxus pick. The pick is Option A, Leptos CSR in a Tauri shell. The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded. The card question and the selected option are in `./0010-desktop-shell-if-dioxus.md`. The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit". Dev Tech Lead mapped that reply to Option A. That mapping is not the question-card pick. This note does not change the accepted Rust UI decision of 2026-11-29. Follow-up, not built here: virtualize the diff view so it renders only the visible rows. Both options exceed 120 ms. The product build does not call `window.__TAURI_INTERNALS__.invoke`. That name is an internal API. This note does not change the spike. See `../follow-ups.md`.

## Consequences
- **Desktop (Q2, Zachary, Nov 29, 2026, 8:47 AM CT):** Ship a desktop app built with Tauri around the Rust UI, plus the browser UI on localhost. Tauri renders through the system webview (https://github.com/tauri-apps/tauri README) and has its own distribution docs (https://v2.tauri.app/distribute/). The Rust core can run inside the Tauri app process or as a local service that the Tauri shell connects to; this is a deployment design item. **Update (2026-12-05, phase 3 Q5, Zachary):** Zachary overrode that open choice. The core always runs as a localhost service. ADR-0014 records the pick. This sentence stays so the override is visible. ADR-0010 accepts Leptos CSR in that Tauri shell. Q23 is closed. Dioxus desktop was not built. Spike S2 did not make that pick.
- Offline: the desktop app must work with no network (PRD R-OFF-1).
- Good: One language for the whole product. Shared Rust types for the `UiPort` API contract.
- Good: Leptos CSR inside Tauri gives one Rust UI for browser and desktop (ADR-0010).
- Bad: Fewer ready-made UI parts. The visual graph editor is the biggest risk.
- Bad: Fewer front-end contributors know Rust UI frameworks.
- Mitigation: The UI is an adapter behind `UiPort` (ADR-0006). If the spike fails, a TypeScript UI can replace it without core changes.

## Zachary's pick (2026-11-29)

**Pick:** Rust UI (Leptos or Dioxus), final pick after spike S2.

**Update (2026-11-29):** **Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both." Dev Architect recommends Leptos CSR in Tauri. That recommendation was not yet a decision. See `../changes/spike-s2b-ui/` and `./0010-desktop-shell-if-dioxus.md`. This note does not change the accepted Rust UI decision.

**Update (2026-12-04, date only):** ADR-0010 is the accepted Leptos vs Dioxus pick. Zachary's pick: Option A, Leptos CSR in a Tauri shell. The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded. The card text is in `./0010-desktop-shell-if-dioxus.md`. The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit". Dev Tech Lead mapped that reply to Option A. That mapping is not the question-card pick. The Rust UI decision in this ADR stays ACCEPTED.

**Pros:**
- One language across core, modules, and UI.
- Compile-time checked types shared between the UI and the core API.
- Fits the "as much as possible in Rust" goal.

**Cons:**
- Smaller UI ecosystem; the graph editor may need custom work.
- Smaller front-end contributor pool.
- Two-framework spike delays the first UI screen.

**Architecture lesson (to explain to an employer):**
> I chose a Rust UI so the whole product shares one language and one set of types, which removes a whole class of API mismatch bugs. I reduced the risk in two ways. First, a short spike compares Leptos and Dioxus on the hardest screen, the workflow graph, before we commit. Second, the UI is only an adapter behind a port, so if the Rust UI ecosystem falls short, we can swap in a different UI without touching the core. The lesson: make bold choices reversible by putting them behind an interface, and test the riskiest part first.
