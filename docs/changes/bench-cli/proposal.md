# Proposal: runnable benchmark command

## Why

The harness records the four ADR-0022 fields, but an operator cannot run it. The tool suite uses marker strings. A saved profile row clears the loop-depth field instead of showing the saved depth.

## What changes

`meldi-bench` runs the suite on the local client. It times the repeats after warm-up. It reads `VmHWM` after that clock. The suite has five JSON tool calls. A selected profile row shows that row's saved depth.

## Capabilities

- New: `bench-cli`: one command prints a redacted summary.
- Modified: `looped-transformer-bench`: real elapsed time, a 1-byte floor, and typed tool fields.
- Modified: `loop-depth-field`: a selected row loads its saved depth.

## Appetite

One slice. No new dependency. No weight pin.

## No-gos

- Do not download a weight.
- Do not pin a model.
- Do not call a real model from tests.
- Do not invent a runtime that applies loop depth.
- Do not change the certificate signature. LM-2 stays open.

## Impact

Core, local command, and the page. The summary stores no prompt, no answer, and no secret.
