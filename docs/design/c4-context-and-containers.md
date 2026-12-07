# C4 Level 1 (Context) and Level 2 (Containers)

- RFC ID: RFC-0001
- Owner: Dev Architect. Reviewers: all specialists.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0001, ADR-0003, ADR-0006, ADR-0007, ADR-0008, ADR-0009. PRD G1 to G9.
- Notation: C4 model (https://c4model.com/). Diagrams use Mermaid flowcharts (https://mermaid.js.org/syntax/flowchart.html).

## 1. Summary

Meldilorn is one local software system. One owner uses it. The system loads modules, runs a workflow, and stores a versioned profile. The UI and the core stay on localhost. Hosted model APIs are optional.

## 2. Context and problem

The product must serve every field, run offline, and keep one user in the MVP (PRD G7, G8, G9, R-AUTH-1). The diagram must show trust boundaries. It must not show an industry as a special user. Personas are roles (PRD section 4.2).

## 3. Goals and non-goals

- Goals: show people, the harness, and external systems. Show the programs inside the harness. Show which calls cross a trust boundary.
- Non-goals: this doc does not make the framework pick. ADR-0010 does. ADR-0012 picks the memory store. It does not open a public port.

## 4. Proposed design

### 4.1 Level 1: System context

```mermaid
flowchart LR
  PWR["Power user P-PWR<br/>[Person]"]
  PRO["Domain professional P-PRO<br/>[Person]"]
  NT["Non-technical user P-NT<br/>[Person]"]
  DEV["Module developer P-DEV<br/>[Person]"]
  ADM["Self-hoster P-ADM<br/>[Person]"]
  H["Meldilorn<br/>[Software system]<br/>Modular agent harness<br/>Versioned profiles"]
  LOCAL["Local model servers<br/>Ollama, llama.cpp<br/>[External system]"]
  HOSTED["Hosted model APIs<br/>OpenAI, Anthropic, Bedrock<br/>[External system]"]
  TOOLS["Tools and MCP servers<br/>[External system]"]
  PWR -->|"Builds and runs profiles"| H
  PRO -->|"Uses a domain profile"| H
  NT -->|"Uses templates and forms"| H
  DEV -->|"Tests a module"| H
  ADM -->|"Runs a private install"| H
  H -->|"Local HTTP, optional"| LOCAL
  H -->|"HTTPS only when the profile asks"| HOSTED
  H -->|"Tool calls after permission and approval"| TOOLS
```

The MVP person is the owner (PRD section 4.2, R-AUTH-1). The other personas are later users of the same design. Domain examples in the PRD are examples. They are not boxes in this diagram.

### 4.2 Level 2: Containers

```mermaid
flowchart TB
  U["Owner<br/>[Person]"]
  subgraph BOX["Meldilorn on one computer or a private server"]
    UI["UI adapter<br/>[Rust: Leptos CSR in Tauri; ADR-0010]<br/>Browser on localhost and a desktop shell"]
    subgraph CORE["Rust core process<br/>Microkernel outside, hexagonal inside"]
      HOST["Module host"]
      PROF["Profile engine"]
      POL["Policy engine"]
      WF["Workflow engine behind WorkflowEnginePort"]
      LOG["Audit log"]
      TRUST["TrustPort built-in verifier"]
    end
    PS[("Profile files and lockfiles<br/>[Local Git]")]
    MEM[("Memory store behind MemoryPort")]
    SEC[("Secret store<br/>Names in profiles, values outside")]
    SBP["SandboxPort adapters<br/>WASM default, container when needed"]
    MOD["Third-party module process"]
  end
  LOCAL["Ollama or llama-server"]
  HOSTED["Hosted APIs"]
  U --> UI
  UI -->|"UiPort only"| CORE
  CORE --> PS
  CORE --> MEM
  CORE --> SEC
  HOST --> TRUST
  POL --> SBP
  SBP --> MOD
  CORE --> LOCAL
  CORE --> HOSTED
```

The core is one Rust binary (ADR-0003, ADR-0006). ADR-0014: that binary always runs as a localhost service. The UI is an adapter. It reaches the core only through `UiPort` (ADR-0007, PRD R-UI-4). A desktop shell wraps that UI (PRD R-UI-5). ADR-0010 picks Leptos CSR in a Tauri shell. Spike S2 did not make that pick. Spike S2b did. The memory box is one SQLite file per profile (ADR-0012).

### 4.3 Level 3: Kernel ports

```mermaid
flowchart TB
  subgraph K["Kernel logic"]
    RUN["Run a profile"]
  end
  RUN --> MP["ModelPort"]
  RUN --> DP["DecisionModelPort"]
  RUN --> TP["ToolPort"]
  RUN --> MEM["MemoryPort"]
  RUN --> UP["UiPort"]
  RUN --> WP["WorkflowEnginePort"]
  RUN --> PP["ProfileStorePort"]
  RUN --> SP["SecretStorePort"]
  RUN --> POL["PolicyPort"]
  RUN --> SB["SandboxPort"]
  RUN --> TR["TrustPort"]
```

A port is a Rust trait (ADR-0006). An adapter implements the trait. `TrustPort` comes from ADR-0009. `SandboxPort` comes from ADR-0008.

### 4.4 Level 3: Sandbox adapters

```mermaid
flowchart LR
  CORE["Core permission check"] --> PORT["SandboxPort"]
  PORT --> WASM["Wasmtime adapter<br/>Default"]
  PORT --> CTR["Podman or Docker adapter<br/>Native code, GPU, or Python"]
  PORT --> OS["OS-level adapter<br/>Later. Not on macOS sandbox-exec"]
  PORT --> CUSTOM["Custom adapter plug-in<br/>Highest trust tier only"]
```

The core checks the grant before it calls the adapter (ADR-0008 rule 5, PRD R-SAFE-7).

### 4.5 Trust boundaries

- Inside the core process, built-in modules are trusted after `TrustPort` says so.
- A third-party module is outside the process (ADR-0001).
- A hosted API is outside the machine. The profile must name it. Offline mode marks it offline (PRD R-OFF-3).
- Secrets never sit in the profile file (PRD R-SAFE-5).

## 5. Alternatives considered

- One diagram that mixes industries into user boxes. The PRD says personas are roles. This design uses roles.
- Mermaid C4 syntax. It is labeled experimental. Flowcharts are the draft choice for support. This is not a new product decision.

## 6. Testing and acceptance

- WHEN a reader opens this doc, THE SYSTEM SHALL show a context diagram and a container diagram. Check: both Mermaid blocks exist.
- The product tests for these boxes live with the ports. See `module-architecture.md` section 6.

## 7. Rollout and migration

No product code moves yet. ADR-0010 names the UI box: Leptos CSR in a Tauri shell.

## 8. Risks and open questions

- The UI framework is Leptos CSR in a Tauri shell (ADR-0010, ACCEPTED 2026-12-04).
- Q23 is closed. The shell is Tauri. Dioxus desktop was not built.
- The memory container is SQLite, one file per profile (ADR-0012). See `data-and-memory.md`.

## 9. Architecture lesson

Draw the trust change on the diagram. The core process is the trusted side. Every arrow that leaves it is a place to check a call.
