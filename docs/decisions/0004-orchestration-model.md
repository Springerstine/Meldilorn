# ADR-0004: Orchestration model

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev AI Harness. Reviewers: Dev Architect, Dev Design.
- Format: MADR (https://adr.github.io/madr/)
- **Zachary's pick: Option C, graph shell with agent-loop steps (as recommended).** Picked Nov 29, 2026, 8:27 AM CT.

## Context and problem

The orchestration model decides how the harness runs steps: in a fixed order, as the model decides, or a mix. It must work with the visual workflow builder (PRD R-WF-1 to R-WF-4), with approvals (R-SAFE-2), and with free agent behavior (R-WF-2).

## Decision drivers

- Must show well in a visual editor.
- Must pause for approvals and resume.
- Must allow flexible agent behavior as models improve.
- Must be testable and repeatable.

## Options

### Option A: Graph / state machine
**Plain summary:** A workflow is a graph of nodes (steps) and edges (paths). State moves from node to node. LangGraph uses this model (https://docs.langchain.com/oss/python/langgraph/overview).
- Pros: Maps directly to a visual editor. Easy to pause, resume, and insert approval steps. Easy to test.
- Cons: Rigid for open-ended tasks. Users must design every path.

### Option B: Agent loop with tools
**Plain summary:** One model runs in a loop. Each turn, it picks a tool or gives an answer.
- Pros: Very flexible. Simple to start. Gets better as models get better.
- Cons: Hard to show in a visual UI. Harder to test and to bound. Less control over cost and actions.

### Option C: Graph shell with agent-loop nodes
**Plain summary:** The outer workflow is a graph. Any node can be an agent loop that chooses its own sub-steps within limits (tools allowed, step budget, approval rules).
- Pros: Visual control at the top level. Flexibility inside nodes. Approvals and limits apply at both levels.
- Cons: More design work. Two concepts for users to learn.

## Recommendation

**Option C.** The Flowise team, when it ended the project, said that "the typical rigid workflow low-code approach quickly hits the limit" as models improve (https://github.com/FlowiseAI/Flowise/discussions/6727). Option C keeps a visual graph but lets a node be a free agent. A simple profile can be a single agent-loop node. [OUR ANALYSIS]

## Consequences (C picked)
- Good: Simple profiles stay simple (one node). Complex profiles get structure.
- Bad: The runtime must enforce budgets and approvals inside agent nodes.
- Follow-up: Node types and state format in `../design/agent-runtime-and-models.md`.

## Architecture lesson

Put **structure where you need control** and **freedom where you need flexibility**. A graph is good at control; an agent loop is good at handling the unknown. Nesting one inside the other lets you set the level of control per step.

## Zachary's pick (2026-11-29)

**Pick:** Option C, graph shell with agent-loop steps (as recommended).

**Pros:**
- The top-level graph maps to the visual editor and gives control points for approvals.
- Agent-loop steps keep flexibility as models improve.
- A simple profile is one agent step, so beginners see one box.

**Cons:**
- Two concepts for users to learn.
- The runtime must enforce budgets, tool limits, and approvals inside agent steps.
- Testing must cover both deterministic graph paths and open-ended agent steps.

**Architecture lesson (to explain to an employer):**
> I used structure where I need control and freedom where I need flexibility. The workflow is a graph, so it is visual, testable, and easy to pause for approval. Any node can be an agent loop with a budget and tool limits. This avoids the trap where rigid low-code workflows stop scaling as models get smarter.
