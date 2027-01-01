# ADR-0025: Meldilorn as the backend for AGInt

- Status: Accepted
- Date: 2027-01-01
- Decider: Zachary Springer (product owner)
- Prepared by: Architecture review, from the draft ADR-0025 of 2027-01-01
- Format: MADR. The number continues the Meldilorn series in `docs/decisions/` (0001 to 0024, as cited by the draft).
- Scope: Documentation only. No code is written under this ADR now.

This file is the same in both repos:

- AGInt: [docs/integration/ADR-0025-meldilorn-backend.md](https://github.com/Springerstine/AGInt/blob/main/docs/integration/ADR-0025-meldilorn-backend.md)
- Meldilorn: [docs/integration/ADR-0025-meldilorn-backend.md](https://github.com/Springerstine/Meldilorn/blob/main/docs/integration/ADR-0025-meldilorn-backend.md)

## Context

Zachary Springer owns two systems that overlap.

1. AGInt ([Springerstine/AGInt](https://github.com/Springerstine/AGInt)) is a local AI hub. It uses TypeScript, React 19, Vite 8, Tailwind 4 and a Tauri v2 desktop shell (`desktop/src-tauri/Cargo.toml`, `package.json`). Today it runs a Node HTTP backend (`src/handoff-server.ts`) and a Python decision-kernel classifier on port 18081 (`src/local-classifier.ts`). It also has routing packs (`src/decide/`), an agent harness (`src/harness/`, `src/run/`), memory tools (`src/memory/`) and top-bar tabs (`src/components/HubShell.tsx`).
2. Meldilorn ([Springerstine/Meldilorn](https://github.com/Springerstine/Meldilorn)) is a Rust 2021 microkernel workspace (`app/Cargo.toml`). It has hexagonal ports (`docs/decisions/0006-application-architecture.md`), a graph shell with agent-loop nodes (`docs/decisions/0004-orchestration-model.md`) and a `DecisionModelPort` for the decision kernel. It runs modules in containers through Podman or Docker with JSON-RPC 2.0 over stdio (`docs/decisions/0016-module-protocol-and-schemas.md`, `app/meldi-core/src/module_host.rs`, `app/meldi-sandbox/src/argv.rs`). It stores keys in the OS keychain (`app/meldi-keystore/`) and calls hosted models over post-quantum (PQ) TLS 1.3 (`app/meldi-local/src/hosted.rs`).

Two routers, two model pickers and two harnesses duplicate code. They also split the security controls.

### Product goal

Zachary set the product goal on 2027-01-01 between 10:45 and 10:51 AM ET.

- The UI uses a Discord structure with ChatGPT-style chat.
- The far-left rail lists modules: General chat, Math research, Eldila storage, Simulations and Projects.
- Each module has a channel list.
- The center holds chat with streaming, edit, branch and regenerate.
- Projects is an in-house project management module in the style of Linear. It has issues, projects, cycles, list and board views, keyboard-first controls and a command palette.
- A simulation opens as an in-app tab or split pane next to chat.
- Everything is in house. Hosting and databases are local. There is no third-party SaaS. The only outside network calls are optional hosted models behind the PQ gate.

### Current local API

The local Meldilorn API exists only in part.

- `app/meldi-local/src/listen.rs` has a loopback listener on `127.0.0.1`. It uses TLS 1.3 only, `X25519MLKEM768` only and `TLS13_AES_256_GCM_SHA384` only.
- It pins a self-signed ECDSA P-384 certificate by SHA-384 (`listen-cert.sha384`).
- It checks a 32-byte bearer token (`listen-token`, mode `0600`) and strict `Host`, `Origin` and `Sec-Fetch-Site` headers.
- It allows at most 16 connections and caps a body at 64 KiB.
- Only `GET /health` exists (line 766 of `listen.rs`). Tests reject chunked transfer and WebSocket upgrades.
- `app/meldi-shell/src/main.rs` does not start the listener. No chat, module, project or render routes exist.

## Decision drivers

Must have:

- One backend. Meldilorn owns routing, orchestration, sandboxing, secrets and local storage. AGInt is a thin UI client.
- Local-first operation. All hosting and databases stay local. Offline use works without network calls (`docs/decisions/0014-core-process-and-bind.md`).
- PQ on every network path, including loopback.
- A strict sandbox. Modules run in unprivileged, read-only, digest-pinned containers with `--cap-drop=ALL` and `--network=none` by default. They get no host GPU or display (`app/meldi-sandbox/src/argv.rs`).
- Compatible licences.

Should have:

- One Meldilorn localhost service for desktop, CLI and browser clients (ADR-0014).
- A small chat slice before AGInt's Node backend is retired.
- Support for the Tauri v2 webviews on Windows (WebView2), macOS (WKWebView) and Linux (WebKitGTK).

## Considered options

### Option A: Meldilorn local daemon and AGInt thin client

Meldilorn runs as a local background service. It serves a PQ TLS 1.3 API on `127.0.0.1`. AGInt connects through a thin Rust PQ bridge in its Tauri shell.

- Pros: It follows ADR-0014. Simulations and long jobs survive a UI restart or crash. Security stays in one Rust process. Other clients can use the same backend later. Each repo builds and releases on its own.
- Cons: A second process must start and be supervised. A local API must be built and versioned. PQ on every local connection adds overhead for fast render streams.

### Option B: Meldilorn embedded in the AGInt process

Compile `meldi-core` into the AGInt Tauri binary, or start it as a one-to-one stdio sidecar.

- Pros: One installer and one process. No local port, certificate or token setup. Direct calls are slightly faster.
- Cons: A UI crash kills running simulations. The Rust lockfiles of the two repos become coupled. It breaks ADR-0014, which keeps the core independent of any one client. A future non-desktop client would need a second mode.

### Option C: Keep AGInt's Node backend

Keep `src/handoff-server.ts` and the AGInt classifier. Call Meldilorn only for sandboxed modules.

- Pros: The fastest first wiring for the existing tabs.
- Cons: It keeps duplicate routers and model pickers. It keeps the weaker Node HTTP security. State splits between AGInt files and `meldi-store`. It does not meet the goal of one backend.

### Option D: Rewrite the AGInt UI in Rust

Rewrite the React UI with Leptos, Dioxus or egui.

- Pros: One language and shared types across the app.
- Cons: It discards a working UI. It loses the mature web tooling for chat, the board and WebGL views. It is much more work for little gain for the user.

## Decision

We will use Option A. Meldilorn runs as a local background service (daemon). AGInt becomes a React UI inside a Tauri shell with a thin Rust PQ bridge. Everything except the UI is Rust. AGInt's Node/TypeScript backend and Python classifier front end are retired.

Zachary made this decision on 2027-01-01 at 11:04 AM ET. He rejected Option B, Option C and Option D.

Lesson: keep long-running compute and security controls in a process that does not depend on the UI lifetime.

## Decisions made by Zachary Springer

Each decision below replaces one item in the "Decisions Required" section of the draft.

### D1. Integration architecture (2027-01-01, 11:04 AM ET)

- Decision: Option A, as stated above.
- Options: A (daemon), B (embedded), C (keep Node backend), D (Rust UI rewrite).
- Pros and cons: see "Considered options".
- Lesson: put the backend in its own process so a UI fault cannot stop a running job.

### D2. Post-quantum on all local traffic (2027-01-01, 11:00 AM ET)

- Decision: PQ TLS 1.3 with `X25519MLKEM768` on all loopback traffic, including simulation render streams. There is no plain Unix socket or named-pipe fast path.
- Options:
  - PQ TLS 1.3 on all loopback traffic. Pros: one rule and one code path for every connection. Cons: some overhead for fast render streams.
  - Also allow an OS-scoped Unix socket (`0600`) or Windows named pipe. Pros: no network exposure and lower latency. Cons: a second transport without PQ, and platform-specific code.
- Standing PQ rule:
  - Key exchange: `X25519MLKEM768`.
  - Signing: Ed25519 + ML-DSA-65.
  - Symmetric encryption: AES-256-GCM or ChaCha20-Poly1305.
  - Hashes: SHA-512, SHA-384 or SHA-3.
  - Flag any third-party fallback.
- Known gap: the loopback certificate signature is ECDSA P-384 today (carry LM-2 in the draft). This does not meet the signing rule. The hybrid Ed25519 + ML-DSA-65 signature must land before release. Security review tracks this item.
- Lesson: one transport rule is easier to audit than a fast path with an exception.

### D3. Storage (2027-01-01, 11:00 AM ET)

- Decision: Zachary chose the "best pick". This is recorded as an embedded local SQLite database for each module. Dev Data sets the final schema and engine details in Phase 0.
- Options: the draft proposed only embedded SQLite per module. No other engine was compared in the draft.
- Pros: SQLite is embedded, needs no server and works offline. A database for each module keeps module data apart.
- Cons: SQLite allows one writer at a time. Cross-module queries need host mediation. [UNVERIFIED] These trade-offs were not measured.
- Lesson: record a delegated "best pick" with the owner who confirms it.

### D4. Simulation panes (2027-01-01, 11:00 AM ET)

- Decision: simulation panes behave like the Grok Build terminal pane. Opening one adds a tab or split pane in the same workspace. The pane can split, maximize and close. Separate OS windows are rejected.
- Rendering default: WebGL2 scene streaming, with frame streaming as the fallback. This is the proposal from Architecture review. It is not verified against how Grok Build renders inside its panes. [UNVERIFIED]
- Options:
  - In-app tab or split pane. Pros: one workspace and one webview. Cons: less screen space for each pane.
  - Separate OS window. Pros: more space. Cons: it fragments the workspace and adds one webview for each window.
- Lesson: match a known interaction that the user already uses, and mark any part of it that was not checked.

### D5. Repositories (2027-01-01, 10:54 AM ET)

- Decision: the public repo [Springerstine/AGInt](https://github.com/Springerstine/AGInt) is the working repo for AGInt. Springerstine/AGInt-private is archived. The Meldilorn repo is [Springerstine/Meldilorn](https://github.com/Springerstine/Meldilorn). The integration documents go into both public repos.
- Licences, as verified in the draft:
  - AGInt: Apache-2.0, with a `NOTICE` file.
  - Meldilorn: Apache-2.0 OR MIT (`Cargo.toml`, `LICENSE-APACHE`, `LICENSE-MIT`).
  - The two licences are compatible under Apache-2.0.
- Lesson: keep one working repo for each product so future work has one source of truth.

### D6. No building now (2027-01-01, 11:00 AM ET)

- Decision: no building now. This package is for future work only.
- Lesson: finish the decisions and documents before any code starts.

### D7. Layout A (2027-01-01, 11:02 AM ET)

- Decision: layout A. It has an icon rail of 72 px and a channel column of 240 px. The channel column can collapse. The AGInt UI/UX rules extend the existing `skills/agint-ui-ux/SKILL.md`. No new skill is added. The global UI/UX layer is `ux-laws`, `ui-deslop` and `unslop`.
- Options:
  - Layout A. Pros: each module keeps its channel list visible, and the column can collapse. Cons: the two columns use 312 px even for a module with few channels.
  - Layout B, a combined sidebar tree with an icon-only mode. Pros: one sidebar shows every module and channel, and icon mode frees the most width. Cons: the tree gets long with many modules, and the mode switch adds one more state. Rejected.
- Lesson: prefer the layout that keeps each module's channels in view.

## Transport

The daemon listens on `127.0.0.1:<port>` over PQ TLS 1.3. The AGInt Tauri shell runs a thin `rustls` bridge. The bridge pins `listen-cert.sha384` and sends `listen-token`. It exposes typed commands and `tauri::ipc::Channel` streams to React. The webview does not connect to the daemon directly, because webviews can reject self-signed certificates and may not negotiate `X25519MLKEM768`. [UNVERIFIED] This webview behaviour was not tested.

| Transport | Verdict |
|---|---|
| Loopback HTTPS with TLS 1.3 and `X25519MLKEM768`, SSE and binary streams | Chosen (D2) |
| Unix domain socket or Windows named pipe | Rejected (D2) |
| Tauri sidecar over stdio | Rejected (D1, Option B) |

## Architecture diagrams

### Containers

```mermaid
flowchart TB
  User([Owner])

  subgraph AGIntApp["AGInt desktop app (Tauri v2 + React)"]
    UI["React workspace UI<br/>rail, channels, chat, board, sim-pane"]
    Bridge["Tauri Rust PQ bridge<br/>rustls X25519MLKEM768 + pin + ipc::Channel"]
    UI <-->|"Tauri IPC and Channel"| Bridge
  end

  subgraph Daemon["Meldilorn local daemon (Rust)"]
    API["Loopback API<br/>127.0.0.1 TLS 1.3 X25519MLKEM768<br/>/health today, /v1 routes planned"]
    Core["meldi-core microkernel<br/>graph shell + decision kernel"]
    ModHost["Module host and gate<br/>JSON-RPC stdio + FD 3 stream"]
    Store["meldi-store + module SQLite"]
    Keys["meldi-keystore OS keychain"]
    Hosted["PQ hosted-model client"]
    API --> Core
    Core --> ModHost
    Core --> Store
    Core --> Keys
    Core --> Hosted
  end

  subgraph Sandbox["Container sandbox (Podman or Docker)"]
    ModProj["Projects module"]
    ModSim["Simulation module"]
  end

  LocalLLM[("Local models on 127.0.0.1")]
  CloudLLM[("Optional hosted models, PQ TLS 1.3")]

  User --> UI
  Bridge <-->|"HTTPS, SSE and binary, PQ TLS 1.3"| API
  ModHost <-->|"JSON-RPC stdio + FD 3"| ModProj
  ModHost <-->|"JSON-RPC stdio + FD 3"| ModSim
  Core <-->|"loopback"| LocalLLM
  Hosted -.->|"optional, blocked when offline_only"| CloudLLM
```

### Chat stream

```mermaid
sequenceDiagram
  autonumber
  actor User as Owner
  participant UI as AGInt chat UI
  participant Bridge as Tauri PQ bridge
  participant API as Meldilorn API
  participant Core as meldi-core
  participant Model as Local or PQ hosted model

  User->>UI: Send, edit or regenerate
  UI->>Bridge: invoke chat_stream
  Bridge->>API: POST /v1/channels/{id}/messages:stream (PQ TLS 1.3, bearer)
  API->>API: Check bearer token, Host, Origin
  API->>Core: Create branch and route the request
  Core->>Model: Start stream
  loop Token stream
    Model-->>Core: Token delta
    Core-->>API: SSE token_delta
    API-->>Bridge: SSE chunk
    Bridge-->>UI: ipc::Channel push
    UI-->>User: Render streaming text
  end
  Core->>Core: Store the branch in meldi-store
  API-->>Bridge: SSE message_done
  Bridge-->>UI: ipc::Channel push
```

### Simulation pane stream

```mermaid
sequenceDiagram
  autonumber
  actor User as Owner
  participant UI as AGInt workspace panes
  participant Bridge as Tauri PQ bridge
  participant Host as Meldilorn module host
  participant Cont as Sandboxed container

  User->>UI: Open simulation in pane
  UI->>Bridge: invoke module_run
  Bridge->>Host: POST /v1/modules/{id}/runs (PQ TLS 1.3, bearer)
  Host->>Host: Check permissions and owner approval
  Host->>Cont: Start container (read-only, cap-drop ALL, network none)
  Host-->>Bridge: run_started (run_id, pane_type)
  Bridge-->>UI: Open tab or split pane bound to run_id
  loop Simulation steps
    Cont-->>Host: FD 3 scene delta or frame
    Host->>Host: Validate header and size, apply backpressure
    Host-->>Bridge: Stream chunk over PQ TLS 1.3
    Bridge-->>UI: ipc::Channel push, WebGL2 or canvas draw
    UI-->>Bridge: frame_ack (scene mode)
  end
  User->>UI: Close pane
  UI->>Bridge: invoke run_detach_or_stop
  Bridge->>Host: POST /v1/runs/{run_id}:stop or :detach
  Host->>Cont: Stop and remove container when stopped
```

## AGInt component changes

| AGInt component | Action | Target |
|---|---|---|
| Python classifier (`src/local-classifier.ts`, `src/classifier-status.ts`, port 18081) | Retire | Meldilorn `DecisionModelPort` |
| Node handoff server (`src/handoff-server.ts`, `src/handoff.ts`) | Retire | Meldilorn daemon API |
| Routing packs (`src/decide/*`) | Retire | `meldi-core` routing |
| Model picker and VRAM planner (`src/planner.ts`, `src/vram-estimate.ts`, `src/gguf-download.ts`) | Move | `meldi-core`, `meldi-local`, `meldi-keystore` |
| Harness, runs and memory (`src/harness/*`, `src/run/*`, `src/memory/*`) | Retire or move | Graph shell (ADR-0004) and `meldi-store` |
| React UI and HUD tokens (`src/components/*`, `src/index.css`) | Keep and evolve | Layout A workspace |
| Tauri v2 shell (`desktop/src-tauri/`) | Keep and evolve | Desktop host and PQ bridge |

## Consequences

Positive:

- One security boundary, one router and one model and key store.
- Local-only databases.
- Simulations keep running when the UI reloads or crashes.

Negative:

- The `/v1` routes on `listen.rs` and the Tauri PQ bridge must exist before AGInt's Node backend can be retired.
- A second process must start and be supervised.

Risks:

- PQ TLS on loopback can slow high-rate render streams. Performance review measures this. Scene streaming lowers the bandwidth.
- WebGPU support varies on WKWebView and WebKitGTK. WebGL2 is the baseline.
- The loopback certificate signature is ECDSA P-384 today (LM-2). It must change to Ed25519 + ML-DSA-65.
- The current listener rejects chunked transfer. SSE and binary streaming need a listener change. [UNVERIFIED] The streaming method is not chosen.
- AGInt's npm dependency licences were not audited. Security review checks them.

## Open items for future work

1. Dev Data confirms the SQLite engine details and the Projects schema (Phase 0).
2. Performance review sets the maximum chunk size (4 MiB proposed) and the FPS budget.
3. Security review plans the hybrid certificate signature (LM-2).
4. The render stream framing is chosen (see the daemon API spec in Meldilorn).

## Related documents

- [AGInt integration index](https://github.com/Springerstine/AGInt/blob/main/docs/integration/README.md)
- [Meldilorn integration index](https://github.com/Springerstine/Meldilorn/blob/main/docs/integration/README.md)
- [Roadmap](01-roadmap.md)
