# ADR-0001: Module plug-in boundary

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Architect. Reviewers: Dev Security, Dev AI Harness.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Option D, hybrid (as recommended).** Picked Nov 29, 2026, 8:27 AM CT.

## Context and problem

The harness is made of modules: models, routers, tools, memory stores, workflow steps, policies, and UI panels. We must decide where a module runs relative to the core. This one choice sets the speed, the security, the languages that module writers can use, and the work to build the core.

## Decision drivers

- A bad or buggy third-party module must not take secrets or crash the core.
- Module writers should not need to learn a new language.
- Local, CPU-only use must stay fast enough.
- Reuse of existing tool ecosystems (for example MCP servers) is a plus.

## Options

### Option A: In-process plug-ins
**Plain summary:** The module is a code package. The core loads it into its own process, like an app loads a library.
- Pros: Fastest calls. Simplest to write and debug. One process to run.
- Cons: A module can read all memory and secrets in the process. A crash in the module stops the core. Module writers must use the core's language.

### Option B: Out-of-process over a protocol
**Plain summary:** Each module runs as its own program. The core talks to it over a protocol, such as MCP (https://modelcontextprotocol.io/), HTTP, or gRPC.
- Pros: Any language works. A crash stays inside the module. Each process can be sandboxed. MCP gives access to many existing tools; goose uses MCP for all its extensions (https://goose-docs.ai/docs/getting-started/using-extensions/).
- Cons: Slower calls. More processes to start, watch, and stop. More to design (lifecycle, health checks).

### Option C: WebAssembly (WASM) modules
**Plain summary:** The module compiles to WASM and runs inside a WASM runtime in the core.
- Pros: Strong, built-in sandbox. Portable across operating systems.
- Cons: Python and ML library support in WASM is still limited [UNVERIFIED: not researched in depth]. No direct GPU access for model work. Fewer contributors know it.

### Option D (hybrid of A and B)
**Plain summary:** Built-in, trusted modules run in-process behind a typed interface. Third-party modules run out-of-process. Tools use MCP by default.
- Pros: Speed for core parts. Isolation for untrusted parts. One interface, two transports.
- Cons: Two ways to load modules. The interface must work the same over both.

## Recommendation

**Option D (hybrid).** One module interface. Two transports: in-process for built-in modules signed by the project, out-of-process for all third-party modules. MCP is the default protocol for tool modules. [OUR ANALYSIS]

## Consequences (D picked)
- Good: We can start with in-process modules for speed and add the out-of-process path for third parties in v1.
- Bad: The contract tests must run against both transports.
- Follow-up: ADR-0005 decides the sandbox for out-of-process modules.

## Architecture lesson

A **boundary** is where trust changes. Inside a process, all code trusts all other code. Across a process boundary, you can check every call. Put the boundary where the trust changes: between your code and other people's code. Design the interface first, then pick the transport. Then you can move a module across the boundary later without a rewrite.

## Zachary's pick (2026-11-29)

**Pick:** Option D, hybrid (as recommended).

**Pros:**
- Built-in modules stay fast because they run inside the core.
- Third-party code runs outside the core, so a bad module cannot read core memory or crash the core.
- With the Rust core (ADR-0003), out-of-process modules can be written in any language, including Python.
- MCP as the tool protocol gives access to existing MCP servers. The official Rust MCP SDK exists (crate `rmcp`, https://github.com/modelcontextprotocol/rust-sdk).

**Cons:**
- Two load paths to build and test.
- Built-in in-process modules must be Rust crates (PyO3 only by written exception, per ADR-0003); this raises the bar for built-in contributions.
- Process management (start, health check, stop) is now core work.

**Architecture lesson (to explain to an employer):**
> I put the module boundary where trust changes. Our own signed modules run inside the core for speed. Anyone else's code runs as a separate process behind a protocol, so I can check every call and contain a crash. I designed one interface with two transports, so a module can move across the boundary without a rewrite.
