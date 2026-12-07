# Result: Spike S1, Laya in Rust

- Result: **INCONCLUSIVE: Python comparison not run.**
- The pass check is: the same answers as the Python package on a fixed set (PRD section 7, tolerance still PROPOSED).
- This spike did not run the Python package. It cannot claim a match. It cannot claim a fail of that check.
- This result blocks three things. It blocks closing spike S1. It blocks a Laya adapter in the product. It blocks the start of the Q15 Python sidecar fallback. The fallback starts only after both Rust paths fail the pass check. This run did not make that comparison.
- Candle did run one local question. ONNX Runtime did not run the checkpoint.

## What ran

- Compiler: `rustc 1.100.1 (20ddd0171 2026-11-25)`. Source: https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/
- Crate pins: `candle-core`, `candle-nn`, and `candle-transformers` 0.11.1. License MIT OR Apache-2.0 (crates.io).
- Device: CPU. No GPU was used.
- Host `MemTotal` from `/proc/meminfo`: 16387328 kB. `nproc`: 4.
- Revision file: `ad9acb9735027bc4eabc1dfb2a15d58bfec0c772`. The Hub API returned that commit for the pin `ad9acb97` (https://huggingface.co/api/models/convaiinnovations/laya/revision/ad9acb97).
- Weight file `model.safetensors` size: 842609210 bytes.
- Weight SHA-256, measured with `sha256sum`: `891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c`.
- That digest is the LFS oid the Hub tree listed for this file. The bytes match the pinned file.
- The runner does not download. A separate shell script can fetch the public files.

## Candle

The release binary loaded the ModernBERT encoder through `candle-transformers` and ran the decision head on one question.

- State text: `I was charged twice. Please refund me.`
- Question type: noul. Instructions: `Is this request about billing?`
- Input tokens: 41.
- Probabilities: false 0.10124552994966507, true 0.8987545371055603.
- `noul` value: 0.8987545371055603.
- Confidence is 1 minus the normalized entropy of the answer probabilities. For each probability `p`, add `-p * ln(p)`. Divide that sum by `ln(k)`, where `k` is the number of options. Subtract the result from 1. The spike code clamps `p` to at least `1e-12` before the log. The measured confidence is 0.5270686149597168.
- Act probability from the head: 1.0. An act probability of exactly 1.0 can show a head-port error. The Python comparison must check it. That check is an open follow-up. This note does not run new code.
- First release run: 2644 ms. `VmHWM` was not read (a prefix bug).
- Second release run, after the bug fix: 1772 ms. `VmHWM`: 2451668 KiB.
- Both runs printed the same probabilities.
- These numbers are not a match to the Python package. The act value 1.0 was not checked against Python.

## ONNX Runtime

- The pinned tree has no `model.onnx`. The runner reports that and does not start a session.
- `ort` 2.0.0-rc.15 is the newest crates.io version. crates.io has no non-rc `ort` version in the version list checked on this date (https://crates.io/crates/ort).
- A feature build with `std`, `download-binaries`, `tls-rustls`, and `copy-dylibs` compiled.
- A local file that is not an ONNX model made the session return: `Load model from /tmp/s1-ort-fake/model.onnx failed:Protobuf parsing failed.`
- So the crate can open a file. It cannot score this checkpoint. The revision has no ONNX export.

## Python sidecar

- Not built. Not linked. The crate manifest has no `pyo3`.
- Do not start that sidecar from this result.

## Follow-up spike S1b (proposed)

Run the Python package and compare answers on a fixed set. The package on PyPI is `laya` 0.5.7 (https://pypi.org/project/laya/0.5.7/). Its `onnx` extra installs `onnx`, `onnxruntime`, and `onnxscript` (https://pypi.org/pypi/laya/json). Use that extra only in a sidecar container. Do not embed it in the Rust crate. This folder does not start S1b.

## Tests

The unit tests in `spikes/s1-laya` pass. They cover the EARS lines in `specs/laya-rust/spec.md`. They do not load the checkpoint.
