# ADR-0016: Module protocol and config schemas

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev Architect. Reviewers: Dev AI Harness, Dev Security.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0001, ADR-0005. Phase 3 Q13 and Q14. PRD R-TOOL-2, R-MOD-1. `../design/module-architecture.md`.
- **Selected option (team pick):** MCP for tools. JSON-RPC 2.0 over stdio for other module types. `schemars` 1.x generates schemas at build and test time. The schema files are committed. A drift test pins the version. Picked 2026-12-05. Phase 3 does not add protocol code.

## Context and problem

Tool modules already use MCP (PRD R-TOOL-2, https://modelcontextprotocol.io/). Other module types had no accepted host protocol. Config schemas are JSON Schema (https://json-schema.org/). `schemars` was PROPOSED and not wired (https://github.com/GREsau/schemars). crates.io lists `schemars` 1.2.3 as the max stable version on the check for this ADR (https://crates.io/crates/schemars). Docs.rs shows 1.2.3 (https://docs.rs/schemars/latest/schemars/). The fit of that crate in this repo is still [UNVERIFIED]. No protocol code is in this change.

## Decision drivers

- One contract. Two transports already exist for in-process and out-of-process modules (ADR-0001).
- Tools stay on MCP.
- Other out-of-process module types need a small, documented protocol.
- The schema file in git must match the Rust type.
- Phase 3 records the choice and does not implement the protocol.

## Options

### Option A: MCP for every module type

**Plain summary:** Memory, policy, sandbox, and the other ports speak MCP.
- Pros: One protocol. The tool path already cites MCP.
- Cons: MCP is a tool protocol. Forcing it onto every port adds concepts those ports do not use. This pass did not test that fit. [UNVERIFIED]

### Option B: MCP for tools, JSON-RPC 2.0 over stdio for other types

**Plain summary:** Tool modules use MCP. Every other out-of-process module type uses JSON-RPC 2.0 (https://www.jsonrpc.org/specification) on stdio.
- Pros: Tools keep the protocol the PRD already names. JSON-RPC 2.0 is a small request and response shape. Stdio needs no listen port. The core can still check the manifest before a call.
- Cons: Two protocols to test. Phase 3 does not add the code. A later slice must write it. Version fit of `rmcp` stays [UNVERIFIED].

### Option C: A custom binary frame

**Plain summary:** The host invents a byte frame for non-tool modules.
- Pros: A tight frame for large payloads.
- Cons: A private protocol is harder for other languages. JSON-RPC already has a version field.

### Option D: Hand-written JSON Schema files

**Plain summary:** Authors edit schema files by hand.
- Pros: No code generator.
- Cons: The Rust type and the file can drift. Nothing fails the build.

### Option E: `schemars` 1.x, committed files, drift test

**Plain summary:** Build and test time use `schemars` 1.x to generate the schema. The repo commits the files. A test fails when the generated file differs. The crate version is pinned.
- Pros: The committed file is what reviewers read. The test catches drift. The pin stops a silent upgrade.
- Cons: The crate is not wired. Its fit is [UNVERIFIED]. Generated text can be noisy in review.

## Decision outcome

**Option B and Option E.**

MCP is the protocol for tools. JSON-RPC 2.0 over stdio is the protocol for other module types. This ADR does not add protocol code in phase 3. P3-11 does not implement that host protocol in this phase. The PRD line for MCP tools stays. The code waits.

`schemars` 1.x runs at build and test time. Schema files are committed. A drift test compares them. The version is pinned. This ADR does not add the dependency.

## Consequences

- Good: The host protocol is no longer an open question.
- Good: Reviewers can read a schema file in git.
- Bad: Phase 3 has a decision and no protocol implementation.
- Bad: `schemars` 1.x is named. Its behavior in this workspace is [UNVERIFIED].

## Architecture lesson

Use the public tool protocol for tools. Use a small standard protocol for the other ports. Commit the schema, and fail the test when the type and the file disagree. Do not ship the protocol in the same change that accepts it.

## Selected option (team pick), 2026-12-05

**Pick:** Phase 3 Q13 and Q14. MCP for tools. JSON-RPC 2.0 over stdio for other module types. ADR now. No protocol code in phase 3. `schemars` 1.x at build and test time. Committed schema files. A drift test. A pinned version.

**Pros:**
- Tools stay on MCP.
- Other modules get a documented protocol without a listen port.
- The schema in git cannot drift in silence.

**Cons:**
- No protocol code in this phase.
- The generator crate is not wired yet.

**Architecture lesson (to explain to an employer):**
> I split the wire protocols by module type. Tools use MCP. Everything else out of process uses JSON-RPC 2.0 on stdio. I generate the config schema at local test time, commit the file, and fail when they differ. The decision is recorded before the code. GitHub Actions is not a gate.
