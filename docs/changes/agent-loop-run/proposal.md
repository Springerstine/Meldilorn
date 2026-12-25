# Proposal: Agent loop run

## Why

A profile run calls the local model once. It does not run a tool. It does not pause for approval. ADR-0004 already accepts a graph with agent-loop steps. The graph can deny a tool and spend a budget. The shell does not use that graph.

## What changes

A profile run starts one agent loop. A plain model answer returns. A tool call is checked against the profile list, the budget, and the rule. A declared tool asks the owner. The page shows the tool and a sanitized input. The tool runs only after the owner approves. Deny clears the pause. Tool output is data for the next model call.

## Capabilities

- New: `agent-loop-run`: R-WF-2, R-WF-4, R-TOOL-3, R-SAFE-2.

## Appetite

One product slice. Two built-in tools. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No weight pin.
- No prompt, answer, or note text in the audit log.
- A set loop depth still fails closed before HTTP.

## Impact

`meldi-core`, `meldi-shell`, and `meldi-ui`. Dev Security reviews the tool read and the approval pause.
