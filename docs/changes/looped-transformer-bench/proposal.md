# Proposal: looped-transformer benchmark harness

## Why

ADR-0022 requires a 16 GB CPU-only record before any weight pin. The record needs peak RAM, tokens per second, tool-call validity, and loop depth. The product has no harness for that record yet.

## What changes

The core gains an offline benchmark harness behind `LocalModelPort`. A runbook tells an operator how to point it at a local llama.cpp server. The page parses profile-list JSON. A failed profile save writes a deny audit row. An unknown loop status says Unknown. A save or a profile switch clears the loop-depth field.

## Capabilities

- New: `looped-transformer-bench`: record the four ADR-0022 fields and fail closed above 16 GiB.
- Modified: `profile-list`: profile names with comma, brace, quote, or newline escapes stay intact.
- Modified: `profile-save`: a save that fails after the allow audit also writes a deny row.
- Modified: `loop-depth-field`: unknown status text is Unknown. Save and profile switch clear the field.

## Appetite

One slice. The harness stays inside the existing crates.

## No-gos

- Do not download a weight.
- Do not pin `Nanbeige/Nanbeige4.3-3B` or `Nanbeige/Nanbeige4.2-3B`.
- Do not add a network call in tests.
- Do not invent a runtime that applies loop depth.
- Do not change the certificate signature. LM-2 stays open.
- Do not add a listener or an endpoint.

## Impact

Core, local client, shell audit, and the page. Dev Security reviews the audit row and the loopback-only host check. The harness stores no prompt, no answer, and no secret.
