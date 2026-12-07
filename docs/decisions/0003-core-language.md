# ADR-0003: Core language and runtime

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Architect. Reviewer: Dev AI Harness.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Option C, Rust core.** Picked Nov 29, 2026, 8:27 AM CT. Added scope, 8:28 AM CT: "Write as much as possible in Rust."
- Note: The team recommended Option A (Python core). Zachary picked Rust. This record states the pick and its real costs honestly.

## Context and problem

We must pick the language of the core runtime (module loader, profile engine, orchestration, policy checks). The choice affects which libraries we can use, how easy it is to package, and who can contribute.

## Decision drivers

- Access to model and ML libraries. Many are Python-first. Laya, for example, ships as a Python package (https://pypi.org/project/laya/).
- Easy install on a laptop and on a self-hosted server.
- Contributor pool for open source.
- Works with ADR-0001 (module boundary) and ADR-0005 (sandbox).

## Options

### Option A: Python core (team recommendation; not picked)
**Plain summary:** Core in Python. Web UI talks to it over a local API.
- Pros: Largest ML and agent ecosystem (LangGraph, CrewAI, Letta are Python-first: https://github.com/langchain-ai/langgraph ; https://github.com/crewAIInc/crewAI ; https://github.com/letta-ai/letta). Laya runs in-process. Many contributors.
- Cons: Harder to package. Slower for heavy core logic. Weaker type safety. Two languages (Python core, TypeScript UI).

### Option B: TypeScript core
**Plain summary:** Core and UI in TypeScript.
- Pros: One language for core and UI. Good plug-in ecosystems.
- Cons: Weak local ML support. Python models need a bridge anyway.

### Option C: Rust core (PICKED)
**Plain summary:** A compiled Rust core. Built-in modules and model clients are Rust. Other-language modules run out-of-process.
- Pros: Fast. Memory-safe. One small binary to ship. Strong types make module contracts (Rust traits) checked at compile time. Good fit for a security-first harness.
- Cons: Slower to build at first. Smaller contributor pool than Python. Python-first ML libraries need a bridge (see Consequences).

## Decision outcome

**Rust is the default language for the whole project** where it is practical: core, built-in modules, model clients, policy engine, profile engine, and module host. Python is used only as an **isolated, out-of-process sidecar** where no practical Rust path exists.

## Consequences

### C1. How the core reaches models (Rust first)
| Target | Rust path | Source | Notes |
|---|---|---|---|
| Ollama | HTTP API via `reqwest`, or crate `ollama-rs` (0.3.7) | https://github.com/pepperoni21/ollama-rs ; https://github.com/seanmonstar/reqwest | Community crate, not official [UNVERIFIED: maintenance level]. |
| llama.cpp | HTTP to `llama-server`, which offers an OpenAI-compatible API; or in-process bindings via crate `llama-cpp-2` (0.1.161) | https://github.com/ggml-org/llama.cpp (README: "Launch OpenAI-compatible API server") ; https://github.com/utilityai/llama-cpp-rs | Prefer HTTP first (process isolation, no C++ build in core). |
| OpenAI | Crate `async-openai` (0.43.0) or plain HTTP | https://github.com/64bit/async-openai | Community crate [UNVERIFIED: not official]. |
| Anthropic | Plain HTTP via `reqwest` against the public Messages API | — | We found no official Anthropic Rust SDK at `github.com/anthropics/anthropic-sdk-rust` (GitHub API: Not Found) [UNVERIFIED: no full search]. |
| Amazon Bedrock | Official AWS SDK crate `aws-sdk-bedrockruntime` (1.158.0) | https://github.com/awslabs/aws-sdk-rust | Official AWS SDK. |
| MCP tools | Official Rust MCP SDK, crate `rmcp` (3.12.0) | https://github.com/modelcontextprotocol/rust-sdk | Official SDK. |

Crate versions: crates.io API, Nov 29, 2026.

### C2. How the core reaches Python-first libraries (for example Laya)
**Resolved by Zachary, Nov 29, 2026, 8:38 AM CT (open question Q15):** Spike Laya in Rust first: `candle`, then ONNX Runtime via `ort`. Use a Python sidecar in its own container only if both fail. The spike is in the PRD release slices (MVP spike S1).

Three paths, in order of preference:
1. **Pure Rust inference** (preferred where it works): Hugging Face `candle` (https://github.com/huggingface/candle) or ONNX Runtime through crate `ort` (https://github.com/pykeio/ort), with `tokenizers` (https://github.com/huggingface/tokenizers). Candle's README lists BERT examples. [UNVERIFIED: ModernBERT/Laya support in candle or an ONNX export of Laya is not tested. Laya's typed-question logic lives in its Python package, so a Rust port may also need to port that logic.]
2. **Out-of-process Python sidecar over the module protocols** (default fallback): Python runs as a separate module process in its own container (ADR-0005). The Rust core talks to it like any other module (ADR-0001). A crash or a dependency conflict stays in the sidecar. **Update (2026-12-05, ADR-0016):** there are two protocols. Tools use MCP. Other module types use JSON-RPC 2.0 over stdio.
3. **PyO3 embedding** (not recommended for the core): PyO3 can "embed Python in a Rust binary" (https://github.com/pyo3/pyo3). But this puts Python, its packages, and its risks back inside the core process, against ADR-0001 and ADR-0005. Allowed only for a built-in module with a written exception.

### C3. UI stack
- **Superseded by ADR-0007 (2026-11-29): Rust UI (Leptos or Dioxus).** Earlier text kept for history: default was **TypeScript web UI** served on localhost by the Rust core (for example with `axum`: https://github.com/tokio-rs/axum). Reason: the visual graph editor needs a mature node-graph library, and the TypeScript ecosystem is largest there [UNVERIFIED: not compared library by library].
- Per Zachary's 8:28 AM scope ("as much as possible in Rust"), the UI design stub (`../design/ui-ux-spec.md`) **evaluates a Rust UI**: Leptos (https://leptos.dev/ ; crate 0.8.23) or Dioxus (https://dioxuslabs.com/ ; crate 0.7.10) compiled to WebAssembly, versus TypeScript. The UI choice gets its own ADR after that evaluation.
- **Tauri** (https://v2.tauri.app/ ; crate 2.13.0) is an option only, for a later desktop wrapper. Tauri renders through the system webview (README), so it can host either a TypeScript or a Rust/WASM UI. Desktop vs browser is open question Q2.

### C4. Effect on ADR-0001 (module boundary)
- Built-in in-process modules are Rust crates that implement core traits (Rust trait objects: https://doc.rust-lang.org/book/ch18-02-trait-objects.html).
- Out-of-process third-party modules can be **any language** (Rust, Python, TypeScript, Go), because they speak the module protocols (MCP for tools, JSON-RPC 2.0 over stdio for other types, ADR-0016). This keeps the contributor pool open even with a Rust core.
- Rust has no stable ABI for loading compiled plug-ins at run time [UNVERIFIED: no source checked in this record]. So third-party modules must not be in-process dynamic libraries. This supports the hybrid boundary.

### C5. Other consequences
- Good: One static binary for the core. Strong types across contracts. JSON Schemas for module config can come from Rust types (crate `schemars`: https://github.com/GREsau/schemars).
- Good: The profile + lockfile model (ADR-0002) matches Cargo's own `Cargo.toml` + `Cargo.lock` pattern (https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html).
- Bad: Slower first milestones than Python. Some ML features arrive later or through the sidecar.
- Bad: Fewer drive-by contributors for the core. Mitigation: any-language out-of-process modules.
- Follow-up: ADR-0007 UI stack (ACCEPTED: Rust UI); ADR for async runtime and HTTP stack; ADR-0006 application architecture (ACCEPTED); ADR-0008 sandbox backends (PROPOSED).

## Zachary's pick (2026-11-29)

**Pick:** Option C, Rust core, and Rust as the default language for as much of the project as practical.

**Pros:**
- Speed, memory safety, and a single binary to ship.
- Module contracts as Rust traits, checked at compile time.
- Strong fit for a security-first design with sandboxed third-party modules.

**Cons:**
- Python-first ML libraries need a pure-Rust port, an ONNX path, or an isolated Python sidecar.
- Slower early progress and a smaller core contributor pool.
- Some community Rust model clients are not official SDKs.

**Architecture lesson (to explain to an employer):**
> I chose Rust for the core because the core is the trust anchor: it loads modules, enforces permissions, and runs workflows, so memory safety and strong types matter most there. I did not let the language choice limit the ecosystem. Model servers are reached over HTTP, and anything that must stay in Python runs as a sandboxed sidecar behind the same module protocols as every other plug-in. The lesson: pick the language for the part you must trust most, and use process boundaries and protocols to reach everything else.
