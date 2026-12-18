# Agent Runtime and Model Routing

- RFC ID: RFC-0003
- Owner: Dev AI Harness. Reviewers: Dev Architect, Dev Data.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-18.
- Related: ADR-0003, ADR-0004, ADR-0006, ADR-0016, ADR-0017, ADR-0022. PRD R-MDL-1 to R-MDL-6, R-WF-1 to R-WF-4, R-OFF-1 to R-OFF-4, R-NFR-3. Phase 3 Q13, Q15, Q26, Q27.

## 1. Summary

A run is a graph. A node can be a fixed step or an agent loop. Chat models and decision models use two ports. Local HTTP is the default path to local models. The core does not embed a model server.

## 2. Context and problem

ADR-0004 picks a graph shell with agent-loop steps. The runtime must pause for approval, stay testable, and keep working offline when the profile uses only local parts (PRD R-OFF-1).

## 3. Goals and non-goals

- Goals: one run state. Pause and resume. Budgets. A clear offline failure. Model clients in Rust.
- Non-goals: no model training in the harness (PRD NG4). No startup network call. No GPU requirement (PRD R-NFR-3).

## 4. Proposed design

### 4.1 Node types

| Node | What it does |
|---|---|
| Step | One call: a model, a tool, or a memory read. The profile names the callee. |
| Agent loop | The model may choose sub-steps. The profile sets the tool list, the step budget, and the approval rules. |
| Approval | The run pauses. The UI shows the action and the inputs. The run continues only after allow (PRD R-SAFE-2). |
| Router | A decision model chooses the next model or tool. The run records the choice and the reason (PRD R-MDL-5, P1). |

A simple profile is one agent-loop node (ADR-0004).

### 4.2 Run state

The engine keeps a run record: profile version id, node id, status, inputs, outputs, and budget use. Status is one of: ready, running, paused, stopped, failed, done. The run reaches done when the graph has no next node.

Pause writes the record. Resume reads the same record. Stop ends the run and keeps the record.

Budgets are PROPOSED fields on the agent-loop node: max steps, max tokens, and max time. The numbers are profile data. This doc does not set default numbers. A budget hit pauses the node and tells the user.

### 4.3 Model ports

`ModelPort` is for chat models. A call has messages and tool definitions. A result has text, tool calls, and usage. The core treats tool-call text from a model as data to check, not as a command to run blindly.

`DecisionModelPort` is for routers and classifiers. A call has a state and typed questions. A result has a typed answer and a probability. It does not return generated chat text (PRD R-MDL-3). Laya is the first candidate. Spike S1 tries it in Rust. See `../changes/spike-s1-laya-rust/`.

### 4.4 Model clients

All clients are Rust. They live behind the ports (ADR-0003 C1).

| Target | Path | Source |
|---|---|---|
| Ollama | HTTP with `reqwest` | https://ollama.com/ |
| llama.cpp | HTTP to `llama-server` | https://github.com/ggml-org/llama.cpp |
| OpenAI | HTTPS | PRD R-MDL-2 |
| Anthropic | HTTPS | PRD R-MDL-2 |
| Amazon Bedrock | Official AWS SDK crate `aws-sdk-bedrockruntime` | https://github.com/awslabs/aws-sdk-rust |
| MCP tools | `rmcp` | https://github.com/modelcontextprotocol/rust-sdk |

HTTP to a local server is preferred over an in-process C++ binding (ADR-0003). Community crates named in ADR-0003 stay optional. They are not a decision of this doc.

ADR-0017 records phase 3 Q15. Own words (2026-12-05, 1:23:59 PM CT): "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm". Selected option (not the team pick): "Record roles only, pick model after test". Team detail, Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. The test records peak RAM, tokens per second, and tool-call validity (PRD R-NFR-3). This doc names no weight file and claims no speed. Team detail: Qwen3-4B, Qwen2.5-1.5B, Qwen3-8B, Q4_K_M, and Apache-2.0 in that ADR. He did not choose these names.

ADR-0022 keeps that split. `DecisionModelPort` stays the Laya port. The local LLM role is a looped transformer behind `LocalModelPort`. The caller may set a per-step loop depth. `LoopDepth` accepts 1 to 8. `LoopDepth::new` returns `None` for 0 and for 9. An adapter that cannot set the depth per request returns `ClientError::LoopDepthUnsupported`. That error happens before an HTTP request. The client does not run the fallback for that error. The client does not add an unverified JSON field to the request body. An absent `loop_depth` keeps the current Ollama and llama.cpp bodies. The answer status is `LoopDepthStatus::RuntimeDefault`. A fallback runs only after `ClientError::Unreachable`. The fallback uses no requested depth.

A future llama.cpp build can load Ouro. That support is not in stock llama.cpp master. The open pull request is https://github.com/ggml-org/llama.cpp/pull/29823. The operator sets the loop count at launch with `--override-kv`. The server README documents that flag (https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md). The same pull request gives the Ouro example `--override-kv ouro.num_loops=int:N`. This client does not send that value on the wire. Ollama issue https://github.com/ollama/ollama/issues/14252 and Candle issue https://github.com/huggingface/candle/issues/3659 are still the watchlist notes. No weight file is pinned. The 16 GB CPU-only record still has to measure peak RAM, tokens per second, tool-call validity, and loop depth.

### 4.5 Offline

WHEN the profile uses only local models and local modules, the run starts with no network (PRD R-OFF-1).

WHILE the network is down, each hosted-API module is marked offline (PRD R-OFF-3). IF a step needs a hosted model, the engine uses the named local fallback, or it pauses the step with a clear message (PRD R-OFF-4). It does not fail in silence.

The core does not call the network at process start. A model client connects only when a step asks for that model.

### 4.6 Tool output

Tool output is data (PRD R-TOOL-3). The engine does not follow instructions found in tool output. The policy engine still applies allow, ask, or deny before a tool runs.

### 4.7 Prompts and personas

A prompt and a persona are fields on the profile. An edit saves a new profile version (PRD R-PRM-1). Preview with variables filled in is P1 (PRD R-PRM-2).

### 4.8 Replay

Phase 3 Q26 (Zachary, 2026-12-05): replay is test-only. The test uses fake models. The same profile version, the same inputs, and the same pins must yield the same tool calls in that test. It is not a claim about hosted model APIs. Product record and replay wait for an ADR. Metric M4 stays a PROPOSED target. The measure is this test mode.

### 4.9 Diagram

The policy engine checks a router call before `DecisionModelPort` runs. An ask rule uses an approve edge. The run does not continue on that edge until the owner allows the action (PRD R-SAFE-2).

```mermaid
flowchart TD
  START["Load profile version and lockfile"] --> NODE["Current node"]
  NODE --> KIND{"Node kind"}
  KIND -->|Step or agent loop| POL["Policy check"]
  KIND -->|Router| POL
  KIND -->|Approval| PAUSE["Pause and show the action"]
  POL -->|Deny| LOG["Audit log and stop the action"]
  POL -->|Ask| PAUSE
  PAUSE -->|Approve| CALL["ModelPort, DecisionModelPort, or ToolPort"]
  POL -->|Allow| CALL
  CALL --> BUDGET{"Budget left?"}
  BUDGET -->|No| PAUSE
  BUDGET -->|Yes| NEXT["Follow the edge"]
  NEXT -->|Next node| NODE
  NEXT -->|No next node| DONE["Status: done"]
```

## 5. Alternatives considered

- A pure agent loop with no graph. ADR-0004 rejected it. A graph gives pause points and a picture.
- A pure graph with no agent node. ADR-0004 rejected it. Models improve, and a rigid graph gets stuck.
- In-process llama.cpp as the default. ADR-0003 prefers HTTP first, so a crash stays out of the core.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-MDL-1 | A fake local HTTP server stands in for Ollama and for llama-server. The client sends one request and reads one response. |
| R-MDL-2 | Fake HTTPS adapters for OpenAI and Anthropic return a fixed payload. No live key is used. |
| R-MDL-3 | A fake `DecisionModelPort` returns a label and a probability and does not return chat text. |
| R-MDL-4 | Change the model id on a step. The next run record uses the new id. The process is not restarted. |
| R-MDL-5 | A router fixture writes the choice and the reason on the run record. |
| R-MDL-6 | The hosted adapter returns unreachable. With a named fallback, the run uses it. Without one, the step pauses. |
| R-WF-2 | An agent-loop fixture cannot call a tool outside its list and cannot pass its step budget. |
| R-WF-3 | A UI edit and a file edit produce the same profile bytes. |
| R-WF-4 | A running fixture exposes pause and stop. |
| R-OFF-1 | The offline test profile starts with the network namespace closed. |
| R-OFF-3 | A hosted module shows the offline mark when the test blocks the network. |
| R-OFF-4 | A step with no fallback pauses with a message. A step with a fallback uses it. |
| R-TOOL-3 | Tool output that contains an instruction string is stored as data. The engine does not add a node from it. |

## 7. Rollout and migration

MVP clients are Ollama, llama.cpp, OpenAI, and Anthropic (PRD section 7). Bedrock, the router record, and the visual graph are P1. Laya follows the S1 result. S1 does not add Laya to the product binary.

## 8. Risks and open questions

- Spike S1 is INCONCLUSIVE. Phase 3 Q27 names spike S1b next. It compares `laya` 0.5.7 in Python with the Rust Candle output. It uses the same pinned revision and weights as S1. The question set and the tolerance are written before the run. The run is in a container. The network is off after one fetch. There is no product sidecar. This doc does not start S1b.
- ADR-0017 names model candidates. It does not name a weight file. Do not invent a size target.
- ADR-0016 picks the host protocol. MCP for tools. JSON-RPC 2.0 over stdio for other module types. Phase 3 does not add protocol code.

## 9. Architecture lesson

Put the graph where you need a pause and a picture. Put the agent loop where the model should choose. Keep both behind a port so a test can use fakes.
