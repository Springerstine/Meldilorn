# Design Docs Index

- Status: Draft. These docs describe the design. They do not add a new decision.
- Sources: ADR-0001 to ADR-0009 (ACCEPTED 2026-11-29), ADR-0010 (ACCEPTED 2026-12-04; Option A, Leptos CSR in a Tauri shell), ADR-0011 (ACCEPTED 2026-11-30; agent design list ACCEPTED 2026-12-05), ADR-0012 to ADR-0018 (ACCEPTED 2026-12-05), ADR-0019 (ACCEPTED 2026-12-10), PRD v0.1, and `../open-questions.md`.
- Language: ASD-STE100. Short sentences. Active voice.
- Template: `rfc-template.md`.
- Diagrams: Mermaid flowcharts. The C4 model names the levels (https://c4model.com/). Mermaid flowcharts keep wide renderer support. Mermaid also has a C4 diagram type. Its docs call that type experimental (https://mermaid.js.org/syntax/c4.html) [UNVERIFIED: renderer support not re-tested here].

A design note marked PROPOSED is not a decision. Do not build the product against it. A new decision needs an ADR. Label the ADR answer. Use "Own words" for typed text only. Use "Selected option (team pick)" or "Selected option (not the team pick)" for a card.

| Doc | Owner | Question it answers | Depends on |
|---|---|---|---|
| `c4-context-and-containers.md` | Dev Architect | Who uses the harness, and which programs run? | ADR-0001, ADR-0003, ADR-0006, ADR-0007, ADR-0008, ADR-0009 |
| `module-architecture.md` | Dev Architect | How does a module plug in? | ADR-0001, ADR-0002, ADR-0003, ADR-0005, ADR-0006, ADR-0008, ADR-0009 |
| `agent-runtime-and-models.md` | Dev AI Harness | How does a run move, and how do models connect? | ADR-0003, ADR-0004, ADR-0006 |
| `profile-model.md` | Dev Data | What is in a profile, and how do versions work? | ADR-0002, ADR-0006 |
| `ui-ux-spec.md` | Dev Design | What does the user see and change? | ADR-0004, ADR-0006, ADR-0007, PRD R-UI |
| `security-and-sandboxing.md` | Dev Security | What stops a bad module, and who is trusted? | ADR-0001, ADR-0005, ADR-0006, ADR-0008, ADR-0009 |
| `data-and-memory.md` | Dev Data | Where do memory and records live? | ADR-0002, ADR-0006, ADR-0011, Q5, Q7 |
| `deployment.md` | Dev Networking | Where does the harness run, and what does it need? | ADR-0003, ADR-0007, ADR-0008, ADR-0009, ADR-0014, November Q3, Q8, Q11, Q17, Q20, phase 3 Q1 |
| `phase3-build-plan.md` | Dev Architect | In which order does the product build proceed? | PRD v0.1, ADR-0001 to ADR-0017, `../follow-ups.md` |
| `trademark-knockout.md` | Dev Architect | What did the Phase 3 Q2 name search find? | Phase 3 Q2. Team search only. It is not legal advice. |
| `spikes/s2b-results.md` | Dev Design | What did the graph and diff spike measure? | ADR-0007, ADR-0010, Q23 |
| `spikes/s3-results.md` | Dev Security | What did the sandbox spike record? | ADR-0008, ADR-0016, PRD section 7 S3 |
| `harness-comparison-spike.md` | Dev AI Harness | How do harness variants compare on one local model? | ADR-0017, PRD R-NFR-3, phase 3 Q26. PROPOSED. Not built. |
| `checked-fd-handoff-options.md` | Dev Security | Why does container binding fail closed, and what are the later options? | ADR-0019. DECIDED. Option A plus Option D. P3-1 / PR3-3 stays open. |
| `looped-transformer-bench.md` | Dev AI Harness | How do you record a 16 GB CPU-only looped-transformer run? | ADR-0022. No weight is pinned. |

## Open picks that these docs do not close

- Spike S1 (Laya in Rust) writes a pass or fail result. See `../changes/spike-s1-laya-rust/`. Q15 already sets the order: candle, then ONNX, then a Python sidecar.
- Spike S2 (Leptos or Dioxus) wrote a comparison. See `../changes/spike-s2-ui/`. Option A is Leptos CSR in Tauri. Option B is Dioxus desktop. Option C is Dioxus web in Tauri. The S2b measurements are in `spikes/s2b-results.md`. ADR-0010 accepts Option A. The owner's words are in that ADR.
- Q23 (Dioxus desktop or a Tauri wrapper) is resolved by ADR-0010. The shell is Tauri. Dioxus desktop was not built.
- Phase 3 Q1 is a selected option (2026-12-05). The selected option is "Publish when the repo goes public". team-pick status not recorded in this repo. Reserve the crate names `meldi` and `meldilorn` when the repo goes public, not before. This phase does not publish crates. The old November label Q24 for that question is retired. See `phase3-build-plan.md`.
- The product build order is `phase3-build-plan.md`. Each phase 3 answer uses the labels in that plan. The ADRs hold the architecture picks.
