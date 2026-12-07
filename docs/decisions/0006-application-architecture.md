# ADR-0006: Application architecture style

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Architect. Reviewers: Dev AI Harness, Dev Data, Dev Security.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Microkernel outside, hexagonal inside (as recommended).** Picked Nov 29, 2026, 8:38 AM CT.

## Context and problem

ADR-0001 to ADR-0005 decide where modules run, how profiles are stored, the language (Rust), the workflow model, and the sandbox. We still need the **shape of the code inside the core**: how parts depend on each other, and where models, tools, memory, the UI, and the workflow engine plug in. The shape must make modules easy to swap (PRD G1) and keep the core testable.

## Decision drivers

- Swap a model, tool, memory store, or UI without touching core logic.
- Test the core with fakes, without real models or networks.
- Load and unload modules at run time (ADR-0001).
- Fit Rust idioms (traits, crates, workspaces).
- Easy to explain to a learner.

## Options

### Option A: Hexagonal (ports and adapters)
**Plain summary:** The core logic sits in the middle. It talks to the outside world only through **ports** (interfaces). **Adapters** connect a port to a real thing, such as Ollama or SQLite. In Rust, a port is a trait and an adapter is a type that implements it. Source: Alistair Cockburn, https://alistair.cockburn.us/hexagonal-architecture/ ; Rust traits: https://doc.rust-lang.org/book/ch18-02-trait-objects.html
- Pros: Swapping a model or store means a new adapter, not a core change. Easy to test with fake adapters. Maps directly to Rust traits.
- Cons: More interfaces to design up front. Says little about run-time plug-in loading.
- Architecture lesson: Depend on what a thing does (the port), not on what it is (the adapter).

### Option B: Clean / onion architecture
**Plain summary:** Rings of code. Inner rings (domain rules) know nothing about outer rings (frameworks, databases, UI). Dependencies point inward only. Sources: Robert C. Martin, https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html ; Jeffrey Palermo, https://jeffreypalermo.com/2008/07/the-onion-architecture-part-1/
- Pros: Strong rule for dependency direction. Domain stays pure and testable.
- Cons: Many layers can be heavy for a small team. Close to hexagonal, with more ceremony. Also says little about plug-ins.
- Architecture lesson: Dependencies should point toward the most stable code: the business rules.

### Option C: Microkernel (plug-in architecture)
**Plain summary:** A small core (the kernel) gives only basic services: load plug-ins, route messages, enforce rules. All features come from plug-ins. Examples of the idea: IDEs and browsers with extensions. Source: Mark Richards, *Software Architecture Patterns* (O'Reilly), ch. 3, https://www.oreilly.com/library/view/software-architecture-patterns/9781491971437/ch03.html [UNVERIFIED: page returned HTTP 403 to our fetch; cited from general knowledge].
- Pros: Matches our product goal exactly: everything is a module. Core stays small and stable. Third parties extend without core changes.
- Cons: Plug-in contracts and versioning are hard to get right. Says little about how the kernel's own code is organized.
- Architecture lesson: Keep the core small and stable; put change at the edges.

### Option D: Pipes-and-filters / event-driven
**Plain summary:** Work flows through a chain of independent steps (filters) joined by pipes, or parts react to events on a bus. Source: Microsoft Azure Architecture Center, https://learn.microsoft.com/en-us/azure/architecture/patterns/pipes-and-filters
- Pros: Steps are independent and easy to reorder. Events decouple parts. Good for streaming and audit logs.
- Cons: Hard to follow the flow when debugging. Approvals and back-and-forth agent loops do not fit a one-way pipe well. Overlaps with the workflow graph from ADR-0004.
- Architecture lesson: Loose coupling costs you traceability; add good logs and IDs when you use events.

### Option E: Entity-Component-System (ECS)
**Plain summary:** Data lives in components attached to entities. Systems run over all entities with certain components. Common in game engines, for example Bevy in Rust. Sources: https://bevy.org/learn/quick-start/getting-started/ecs/ ; https://github.com/SanderMertens/ecs-faq
- Pros: Very flexible composition. Fast for many similar objects. Strong in Rust (Bevy).
- Cons: Built for simulations and games with many objects per frame, not for request/response agents. Unfamiliar to most contributors. Hard to map to plug-in contracts.
- Architecture lesson: A pattern that is great in one domain can be a poor fit in another; match the pattern to the workload.

## Recommendation

**Microkernel outside + hexagonal inside.** [OUR ANALYSIS]
- **Outside (microkernel):** The Rust core is a small kernel: module host, profile engine, policy engine, and event log. All features (models, tools, memory backends, UI panels, workflow node types) are modules (ADR-0001).
- **Inside (hexagonal):** The kernel's logic talks to the world only through ports, defined as Rust traits:
  - `ModelPort` (chat models) and `DecisionModelPort` (routers/classifiers such as Laya)
  - `ToolPort` (built-in tools and MCP tools)
  - `MemoryPort` (session, long-term, knowledge store)
  - `UiPort` (the API the UI calls; the UI is an adapter, so TypeScript or Rust UI can swap)
  - `WorkflowEnginePort` (the graph + agent-loop engine from ADR-0004 sits behind a port, so it can be replaced)
  - Also: `ProfileStorePort`, `SecretStorePort`, `PolicyPort`, `SandboxPort`
- Adapters implement ports. An in-process adapter is a Rust crate. An out-of-process adapter is a thin Rust client for the module protocols that talks to a sandboxed module in any language. ADR-0016 names both protocols: MCP for tools, and JSON-RPC 2.0 over stdio for other module types.
- Events (Option D) are used only for the audit log and UI updates, not as the main control flow.

## Consequences
- Good: The product idea ("everything is swappable") and the code shape match.
- Good: Every port gets a fake adapter for tests.
- Bad: More traits to design before the first feature. Port design needs care to avoid leaking one provider's quirks.
- Follow-up: Port list and trait sketches in `../design/module-architecture.md`. Cargo workspace layout in a later ADR.

## Architecture lesson

Architecture styles can **nest**. The outer style answers "how does the system grow?" (microkernel: by plug-ins). The inner style answers "how does the core stay clean?" (hexagonal: by ports). Pick each style for the question it answers best.

## Zachary's pick (2026-11-29)

**Pick:** Microkernel outside, hexagonal inside.

**Pros:**
- The code shape matches the product promise: every feature is a swappable module.
- The kernel stays small, stable, and easy to audit (it is the trust anchor from ADR-0003).
- Ports are Rust traits, so the compiler checks every adapter against its contract.
- Each port gets a fake adapter, so the core is testable without real models, networks, or containers.
- The workflow engine and the UI sit behind ports, so either can be replaced later.

**Cons:**
- Many traits to design before the first feature ships.
- Poorly designed ports can leak one provider's quirks into the core.
- Two patterns for new contributors to learn.

**Architecture lesson (to explain to an employer):**
> I combined two styles because they answer two different questions. "How does the system grow?" Microkernel: a small trusted kernel, and everything else is a plug-in. "How does the kernel stay clean?" Hexagonal: the kernel talks to models, tools, memory, the UI, and even the workflow engine only through ports, which in Rust are traits. A new model provider is a new adapter, not a core change, and every port has a fake for tests. The lesson: architecture styles can nest, and you choose each one for the question it answers best.
