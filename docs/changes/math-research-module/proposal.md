# Proposal: Math research module

## Why

ADR-0024 is ACCEPTED. Wave 4 needs a frozen contract for the math research module. Wave 0 froze those contracts. Later workers filled the stubs. This change folder records the math module work.

## What changes

The core gains proof-checker, proof-store, and proof-log ports, fail-closed stubs, and the PROVED rule. JSON-RPC method names for start and model request are frozen. Resource limits stay TBD.

Zachary decided on Dec 29, 2026, 7:40 AM ET: option C now, option A in the next PR. Every proof verdict is NOT PROVED until comparator and real Lean land. A code change is the only way to return PROVED. The custom harness is not trusted.

## Capabilities

- New: `math-research-module`: R-MOD-1, R-SAFE-6, R-SAFE-7, R-MDL-2, R-OFF-5, R-SAFE-4.

## Appetite

One contract-freeze wave. No Lean spawn. No Mathlib download. No benchmark run.

## No-gos

- Wave 0 did not implement the math module. Later waves filled the ports.
- Do not invent Lean timings or benchmark scores.
- Do not set resource limit numbers before the measurement spike.
- Do not add a crate in this freeze. `Cargo.toml` stays with the integrator.
- Do not implement PR 53 carryovers in this freeze.
- No GitHub Actions or CI change.
- Do not return PROVED in this PR. Do not add a flag that turns PROVED on.

## Impact

`meldi-core` ports and stubs. Later workers fill the checker, the store, the log, and module-to-host routing. Dev Security reviews the container path, the PQ gates, and the audit record.
