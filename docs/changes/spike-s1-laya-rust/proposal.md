# Proposal: Spike S1, Laya in Rust

## Why

Q15 says to try Laya in Rust before a Python sidecar. The PRD pass check is the same answers as the Python package on a fixed set. This spike tries that path and writes a result either way (Q19).

## What changes

- A local runner under `spikes/s1-laya/`.
- The runner reads a pinned local checkpoint. It does not download at start.
- It tries candle first. It reports the ONNX path second.
- No Python runtime is linked into the crate.

## Capabilities

- New: `laya-rust`: a measured try of the pinned Laya revision in Rust.

## Appetite

One short spike. The time box stops when candle and the ONNX check have a recorded result, pass or fail (Q19).

## No-gos

- Do not put Python or PyO3 in the crate.
- Do not call the network from the runner.
- Do not publish a crate (Q24).
- Do not add Laya to a product core. The product core is not in this change.
- Do not treat a spike result as a selected option. A spike result is Team detail.

## Impact

Docs and a spike crate only. Dev Security should review the commit because it fetches a model during the measured run and it adds a native ML dependency. The runner itself does not fetch.
