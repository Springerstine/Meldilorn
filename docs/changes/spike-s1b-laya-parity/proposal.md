# Proposal: Spike S1b, Laya parity

## Why

Spike S1 loaded the pinned Laya checkpoint with candle. It did not run the Python package. The pass check stayed open. Phase 3 Q27 selects spike S1b next. S1b compares `laya` 0.5.7 in Python with the Rust candle output.

## What changes

- A question file and a tolerance file under `spikes/s1b-laya-parity/`.
- A container that runs the Python package and the candle runner with the network off.
- Pinned wheel versions and SHA-256 hashes.
- A result that records the measured differences.

## Capabilities

- New: `laya-parity`: a measured comparison of one pinned checkpoint.

## Appetite

One spike. The run records pass or fail (Q19).

## No-gos

- Do not edit `app/`.
- Do not add `pyo3` to a crate.
- Do not add a product sidecar.
- Do not ship Laya in the product.
- Do not add a GitHub workflow.
- Do not change the candle math to chase a pass.
- Do not publish a crate (phase 3 Q1).

## Impact

Docs and spike code only. The container reads a local model directory. Dev Security should review the commit because it adds a native ML run and a third-party Python package pin. The measurement container does not listen.
