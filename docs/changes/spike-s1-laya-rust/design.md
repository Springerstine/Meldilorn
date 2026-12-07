# Design: Spike S1

This spike is an experiment. It is not the product `DecisionModelPort`.

## Path

1. The caller passes a local directory.
2. The runner checks `revision.txt` against the full id `ad9acb9735027bc4eabc1dfb2a15d58bfec0c772`. A shorter prefix is not enough. It then checks the SHA-256 of `model.safetensors`. The expected digest is `891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c`. A mismatch stops the run before the model load. The fetch script checks the same digest and deletes the file on mismatch.
3. Candle loads `model.safetensors` through `candle-transformers` ModernBERT. Weight names in the file start with `encoder.`. The candle module looks up `model.`. The runner renames the lookup.
4. A small decision head scores one MASK token per option. The text layout is local Rust. It follows the checkpoint's question shape: type, instructions, options, then the state.
5. If candle fails, the runner looks for `model.onnx`. The pinned Hub tree has no ONNX file. The crate does not export one with Python.
6. A fetch script can download the public files. The binary does not call that script.

## CPU

The device is CPU only. The hardware floor is 16 GB RAM (PRD R-NFR-3). The run records the host it used. It does not claim the floor until a run on that floor exists.

## License of dependencies

`candle-core`, `candle-nn`, and `candle-transformers` 0.11.1 use MIT OR Apache-2.0 (crates.io). The spike crate stays `Apache-2.0 OR MIT`.

## ONNX Runtime binary (SHOULD-ML2-1)

The optional `ort-backend` feature stays off by default.

`ort-sys` 2.0.0-rc.15 does check a SHA-256. The expected digest is a column in `build/download/dist.tsv` inside that crate. `Cargo.lock` pins `ort-sys` 2.0.0-rc.15. The published sources are `build/download/dist.tsv` and `build/main.rs` (https://docs.rs/crate/ort-sys/2.0.0-rc.15/source/build/download/dist.tsv).

Three risks remain:

- The build fetches the archive at build time from a third-party CDN (`cdn.pyke.io`, listed in `dist.tsv`).
- The archive is a third-party prebuilt binary. This repo does not build ONNX Runtime from source.
- `build/main.rs` extracts the archive, then compares the hash. A mismatch stops the rename. The extracted files can already be on disk.

Do not enable `ort-backend` for product code until a later change uses a pinned system package or a vendored build with a recorded hash. This note does not start that work.

## Linux linker setting

`.cargo/config.toml` sets `linker = "gcc"` for the target `x86_64-unknown-linux-gnu`. That setting applies to every x86_64 Linux host that uses this repo. It is meant for spike work only. A product build must not depend on it. The comment in that file says "this Linux host." The setting is wider than that comment. This note does not change the file.

## What this design does not decide

- It does not accept Laya as a shipped module.
- It does not pick a Python sidecar image.
- It does not set the PRD match tolerance. That tolerance is still PROPOSED.
