# Module and Plug-in Architecture

- RFC ID: RFC-0002
- Owner: Dev Architect. Reviewers: Dev AI Harness, Dev Security.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0001, ADR-0002, ADR-0003, ADR-0005, ADR-0006, ADR-0008, ADR-0009. PRD R-MOD-1 to R-MOD-7, R-NFR-6, R-NFR-7.

## 1. Summary

One module contract has two transports. A built-in module is a Rust crate in the core process. A third-party module is another process. The core loads it only after a trust verdict and a permission check. The sandbox adapter then runs it.

## 2. Context and problem

PRD G1 says every major part is replaceable. ADR-0001 puts the boundary where trust changes. ADR-0006 makes that boundary a set of ports. This doc names the types, the contract, and the life cycle.

## 3. Goals and non-goals

- Goals: one contract. Two transports. A manifest for every module. A lockfile pin for every profile version.
- Non-goals: no public registry in the MVP (PRD R-MOD-6, November Q4: who publishes modules). Phase 3 Q4 is the product workspace. It is a different question. No in-process load of a third-party native library. No Python inside the core process (ADR-0003).

## 4. Proposed design

### 4.1 Module types

| Type | Port | Examples |
|---|---|---|
| Chat model | `ModelPort` | Ollama HTTP, llama-server HTTP, OpenAI, Anthropic, Bedrock |
| Decision model | `DecisionModelPort` | A router or classifier, such as Laya |
| Tool | `ToolPort` | Built-in tool, or an MCP server |
| Memory store | `MemoryPort` | Session store, long-term store |
| Workflow engine | `WorkflowEnginePort` | Graph plus agent-loop steps |
| Policy | `PolicyPort` | Allow, ask, or deny |
| Profile store | `ProfileStorePort` | Files plus a lockfile in local Git |
| Secret store | `SecretStorePort` | Values by name, outside the profile |
| Sandbox | `SandboxPort` | Wasmtime, Podman, Docker |
| Trust verifier | `TrustPort` | Built-in project key or owner key |
| UI | `UiPort` | The Rust UI adapter |

UI panels and workflow node types are modules of those ports. They are not a second contract.

### 4.2 Contract

A module contract has four parts (PRD R-MOD-1):

1. **Type.** One row from the table above.
2. **Version.** Semantic Versioning 2.0.0 (https://semver.org/spec/v2.0.0.html).
3. **Config schema.** A JSON Schema document (https://json-schema.org/). ADR-0016 (Zachary, 2026-12-05, phase 3 Q14): generate it from the Rust type with `schemars` 1.x (https://github.com/GREsau/schemars) at build and test time. Commit the schema files. A drift test fails when they differ. Pin the crate version. The crate is not wired in this phase. The fit is [UNVERIFIED].
4. **Permission manifest.** Files, network, shell, secrets, and the sandbox backends the module can use (ADR-0005, ADR-0008).

The core refuses a load when the contract major version is outside the range the core accepts. It shows the reason in plain words (PRD R-MOD-3).

### 4.3 Two transports

- **In-process.** A built-in module is a Rust type that implements the port trait. It runs in-process only when the project signs it (ADR-0001). Third-party modules do not use this path.
- **Out-of-process.** Any language may speak the module protocols. There are two. ADR-0016 (selected option, team pick, 2026-12-05, phase 3 Q13): tool modules use MCP (https://modelcontextprotocol.io/). Other module types use JSON-RPC 2.0 over stdio (https://www.jsonrpc.org/specification). The Rust MCP client is `rmcp` (https://github.com/modelcontextprotocol/rust-sdk) [UNVERIFIED: version fit not tested in this phase]. Phase 3 does not add protocol code.

The same contract tests run on both transports (ADR-0001 consequences).

The Rust ABI for a dynamic library is not a stable contract. The Rust reference says the layout of most types is not specified (https://doc.rust-lang.org/reference/type-layout.html). The core does not load a third-party Rust `.so` or `.dylib` into the process.

### 4.4 Python

Python is a sidecar module. It runs out of process, in a container, with the same manifest (ADR-0003, PRD R-NFR-6, R-NFR-7). The core does not embed Python. PyO3 in the core needs a written exception (ADR-0003).

### 4.5 Where modules come from

The MVP installs modules from the owner or from a local folder (PRD R-MOD-6, November Q4). A public registry is P2 (PRD R-MOD-7) and still needs `TrustPort`. Phase 3 Q4 is the workspace ADR. It is not this rule.

### 4.6 Life cycle

The host does these steps in order:

1. Read the manifest.
2. Ask `TrustPort` for a verdict. Log it. Stop on a reject (PRD R-SAFE-15).
3. Check the contract version.
4. Show new permissions. Wait for the owner when the rule is ask.
5. Ask `SandboxPort` to start the module when it is out of process.
6. Health-check the process.
7. Route calls.
8. Stop the process on profile close, failure, or owner request.

A crash in an out-of-process module does not stop the core. The host records the crash and shows a plain-language error.

### 4.7 Versions and the lockfile

The profile names a version range. The lockfile pins the exact version and a content hash (ADR-0002). An upgrade is a user action. The UI shows the change first (PRD R-MOD-4).

### 4.8 Cargo workspace

ADR-0013 (Zachary, 2026-12-05, phase 3 Q4): grow `app/` into the one product workspace. One lockfile. The first kernel crate is `meldi-core`. Kernel crates take no Tauri dependency. Spikes stay apart. `meldi-core` is in `app/`. It checks one read grant and opens one host file. The other kernel crates are not in this tree. The spike workspace at the repo root stays the spike workspace.

### 4.9 Error handling

- Unknown type, bad version, missing manifest, trust reject, and sandbox refuse are load errors. The UI shows the reason. The audit log stores the reason.
- A call to a dead module is a run error. The workflow engine applies the step's failure rule. It does not hide the error.

### 4.10 Security

See `security-and-sandboxing.md`. The host never skips the trust check or the permission check.

## 5. Alternatives considered

- In-process dynamic libraries for third-party Rust. Rejected. The type layout is not a stable ABI (https://doc.rust-lang.org/reference/type-layout.html). ADR-0001 already puts third-party code out of process.
- One transport only. Rejected by ADR-0001. Built-in modules stay fast. Third-party modules stay isolated.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-MOD-1 | A fixture manifest without a type, a version, a schema, or a permission list fails to load. |
| R-MOD-2 | Swap a fake `ModelPort` adapter. Assert the rest of the profile file is unchanged. |
| R-MOD-3 | Load a fixture with a major version the core rejects. Assert the error text names the versions. |
| R-MOD-4 | A newer pin is shown and is not written until the test calls the confirm action. |
| R-MOD-5 | The contract test kit runs one passing and one failing fake module. The in-process kit is `meldi-core` feature `testkit`. Owner decision, Dec 16, 2026: Option A, kit in meldi-core behind feature testkit. Source: Zachary Springer, Dev Tech Lead chat. Design options: Dev Architect R-MOD-5 note. |
| R-MOD-6 | A load from a path outside the owner set and the local-folder set fails. |
| R-NFR-6 | The core package graph has no Python embed. A review test can grep the workspace for `pyo3`. |
| R-NFR-7 | A Python sidecar fixture starts only through `SandboxPort`. |

R-MOD-5 has an in-process kit. The other rows in this table are not tests in this tree. Spike tests cover the spike requirements only.

## 7. Rollout and migration

Built-in modules ship first, in process. The in-process contract test kit is in `meldi-core` behind feature `testkit`. Owner decision, Dec 16, 2026: Option A, kit in meldi-core behind feature testkit. Source: Zachary Springer, Dev Tech Lead chat. Design options: Dev Architect R-MOD-5 note. Out-of-process modules wait for the protocol slice. That slice is not built.

## 8. Risks and open questions

- Port traits can leak one vendor's quirks (ADR-0006 cons). Review each trait before the first adapter.
- ADR-0016 picks MCP for tools and JSON-RPC 2.0 over stdio for other module types. Phase 3 does not add that protocol code.
- ADR-0016 picks `schemars` 1.x. The crate is not wired. The fit is [UNVERIFIED].

## 9. Architecture lesson

Design the trait first. Then choose the transport. A module can move from inside the process to outside the process without a change to its callers.
