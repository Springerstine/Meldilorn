# Vision: Press Release and FAQ (PR/FAQ)

- Owner: Dev Architect. Reviewer: Dev Design. Approver: Zachary.
- Status: Draft v0.1. Not approved.
- Method: Amazon "working backwards" PR/FAQ. Source: https://www.workingbackwards.com/concepts/working-backwards-pr-faq-process
- Note: This is a future press release. It describes the goal, not the current state. Nothing here is built yet. Product name: **Meldilorn** (short name **Meldi**), chosen by Zachary Nov 29, 2026, 9:56 AM CT. The name comes from C.S. Lewis, *Out of the Silent Planet*: the island where different races meet under one governor. A real trademark search and legal advice are required before any public use of the name.

---

## Press release

**Meldilorn: Build your own AI agent harness. Swap any part. Save a version for each job.**

*Open-source AI agent harness that runs on your own computer or your own server.*

**The problem.** AI agent tools force a choice. Code libraries are flexible, but only programmers can use them. Visual builders are easy, but they lock you into one design. When a part changes, such as a new model or a new tool, you often must rebuild. Every field needs a different agent setup: an engineer, a film editor, a lawyer, an accountant, and a teacher all use different tools, rules, and data. Today, each person must build and keep that setup by hand.

**The solution.** Meldilorn is built from modules. Each part is a module: a model, a model router, a tool, a memory store, a workflow step, or a safety rule. A technical user can replace or upgrade a module in code. A non-technical user can change the same parts from the UI. Both edit the same saved file.

The core idea is the **harness profile**. A profile is a saved, versioned set of choices for one job. It holds the models, the tools, the prompts and personas, the workflow, the memory settings, and the safety and approval rules. You can save a new version, compare two versions, roll back, copy a profile, and share it.

A profile tailored to one field or job is a **domain profile**. Meldilorn is for every industry. The core has no built-in industry logic; domains come from profiles and modules. Some **examples (illustrative only)**:

- An engineer makes a **"CAD + simulation" profile**. It uses a local model for private design files, a hosted model for hard reasoning, and tools that call the solver. It asks for approval before it overwrites a model file.
- A film editor makes a **"scene fine-tuning" profile**. It uses tools for the edit timeline and previews, with a persona tuned for pacing and continuity. It keeps every change undoable.
- A lawyer makes a **"contract review" profile** that runs fully offline with a local model and asks before any export.
- An accountant makes a **"month-end close" profile** that can read ledgers but is denied any payment action.
- A teacher makes a **"lesson planner" profile** with curriculum documents as its memory.

These are examples, not a list of supported industries.

**Models.** Meldilorn works with local models through Ollama and llama.cpp, with hosted APIs such as OpenAI, Anthropic, and Amazon Bedrock, and with small router and classifier models such as Convai's open Laya model. A router can choose the right model or tool for each request.
- Ollama: https://ollama.com/ ; llama.cpp: https://github.com/ggml-org/llama.cpp ; Laya (Apache-2.0, text-classification): https://huggingface.co/convaiinnovations/laya

**Where it runs.** As a desktop app or in the browser on your own computer, or self-hosted on your own server. **It works fully offline** with local models and local modules. No cloud account is needed for local models. Nothing is open to the public internet by default.

**Quote (placeholder).** "I wanted one harness that I could rebuild part by part, and a saved setup for each kind of work. Now I switch from one domain profile to another in one click." (Zachary, placeholder quote, not real.)

**How to start (future).** Install it on your computer. Pick a starter profile. Connect a local model. Change any part from the UI, or edit the profile file in code.

---

## External FAQ (for users)

**Q: Who is it for?**
A: First, for Zachary as the only user. Later, for anyone in any industry, as an open-source project. Users include programmers who want to swap modules in code, domain professionals who want an agent inside their own tools, and non-technical people who want to change settings in a UI.

**Q: Is it a desktop app?**
A: Yes. It ships as a desktop app (a Tauri wrapper around the Rust UI) and as a browser UI on your own computer.

**Q: Do profiles share memory?**
A: No, not by default. Each profile has its own memory. You can opt in to share chosen memory between profiles, and turn it off at any time.

**Q: What can I change from the UI?**
A: You can swap models, add or remove tools, edit prompts and personas, build workflows visually, change memory settings, and set safety and approval rules. You can save each set of changes as a new profile version.

**Q: What is a harness profile?**
A: A saved file that holds all the choices for one job. It has a version history. You can compare, roll back, copy, export, and import profiles.

**Q: Does it need the internet?**
A: No. Offline use is required: a profile with local models and local modules runs with no network. Hosted APIs need the internet and your own API key; when you are offline, the harness marks those parts "offline", tells you which steps cannot run, and keeps local steps working. You can also mark a profile "offline only".

**Q: What does it cost?**
A: The software is free and open source under a dual license, **Apache 2.0 or MIT** (SPDX: `Apache-2.0 OR MIT`), the common Rust convention (https://rust-lang.github.io/api-guidelines/necessities.html). This is a project decision, not legal advice. Hosted APIs charge you directly. Local models cost only your hardware and power.

**Q: Is it safe to add a module from someone else?**
A: Each module must state what it needs, such as files, network, or secrets. The harness gives it only that. Third-party modules run in a sandbox (see ADR-0005, PROPOSED). Risky actions can require your approval.

**Q: Can I use my own tools?**
A: Yes. You can write a module. (PROPOSED: tools can also connect through the Model Context Protocol, MCP: https://modelcontextprotocol.io/)

---

## Internal FAQ (for the team)

**Q: Why build this when LangGraph, Dify, n8n, Open WebUI, and others exist?**
A: In our Phase 1 scan, no single project had all of these: swappable module contracts, versioned domain profiles as the core object, per-profile safety rules, local + hosted + classifier models in one model, and a permissive license. [OUR ANALYSIS.] Also, two well-known projects were archived in 2026: AutoGen (https://github.com/microsoft/autogen) and Flowise (https://github.com/FlowiseAI/Flowise/discussions/6727). A harness that does not depend on one framework lowers that risk.

**Q: What is the biggest risk?**
A: Scope. A visual builder, a plugin system, a profile system, and a sandbox are each large. We must slice the MVP small. A second risk: the Flowise team said rigid low-code workflows "hit the limit" as models improve. Our answer: the UI and code edit the same profile file, and a workflow step can be a free agent (ADR-0004).

**Q: What will we not build (at first)?**
A: Multi-tenant hosting. A public module marketplace. A mobile app. Model training. Paid features. Public internet exposure.

**Q: How do we know it works?**
A: See PRD success metrics. All targets there are PROPOSED.

**Q: What must Zachary decide first?**
A: ADR-0001 to ADR-0005 are decided (2026-11-29; Rust core). Next: ADR-0006 (application architecture), the UI stack, and the open questions in `../open-questions.md`.
