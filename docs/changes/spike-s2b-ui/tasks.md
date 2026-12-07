# Tasks: Spike S2b, graph and diff screen

The code is `../../../spikes/s2b/`. The result table is `../../design/spikes/s2b-results.md`.

- [x] 1. Build the agent and memory graph (500 nodes, 1,000 edges, pan, zoom, select) in Leptos CSR, and load that page from the Tauri shell (covers R-UI-2, R-UI-5, ADR-0007).
- [x] 2. Build the side-by-side diff of two files of 2,000 lines in the Leptos page and in the Dioxus page (covers R-PROF-2, ADR-0007).
- [x] 3. Run a basic accessibility check on the graph view and the diff view in both frameworks (covers R-NFR-5). **Selected option (team-pick status not recorded).** The card text is "Keep the accessibility check in the graph and diff test." The card was answered at 5:33:09 PM CST on Nov 29, 2026. Record what was checked. Do not claim WCAG 2.2 AA.
- [x] 4. Keep the Dioxus desktop feature gated until the glib crate is at least 0.20. If that gate blocks the desktop renderer, record the block and measure the web build as a substitute (covers Q23). Do not treat that target as the product shell.
- [x] 5. Record cold builds, incremental builds, and optimized wasm sizes. Keep the logs under `../../../spikes/s2b/logs/` (covers Q19).
- [x] 6. Write `../../design/spikes/s2b-results.md` with the measurements. A recommendation is Team detail (covers ADR-0007, ADR-0010). The card answers are in the proposal.
