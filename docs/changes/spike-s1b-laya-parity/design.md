# Design: Spike S1b

This spike is a measurement. It is not a product adapter.

## Pins

The checkpoint revision is `ad9acb9735027bc4eabc1dfb2a15d58bfec0c772`. The weight SHA-256 is `891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c`. Those values are the S1 pin. `pins/checkpoint.sha256` records the SHA-256 of each local file.

The Python package is `laya` 0.5.7. The wheel SHA-256 is `5dbdf3822196189bd9668719f848a3cac9ad0dfc771c3029b82cfc638965071c`. That digest matches the PyPI file (https://pypi.org/project/laya/0.5.7/). `pins/requirements.txt` pins every installed distribution and its SHA-256.

The resolver ran inside `python:3.12-slim` with `pip install laya==0.5.7 --dry-run --report` and the extra index `https://download.pytorch.org/whl/cpu`. It selected `torch` 2.15.0+cpu and `transformers` 5.26.0. The package requirement is `transformers>=4.48.0` (sdist `pyproject.toml`). Whether the laya test suite passes on transformers 5.26.0 is [UNVERIFIED]. This spike does not run that suite.

The base image is `docker.io/library/python:3.12-slim@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016`.

The package table `PINNED_REVISIONS` names commit `55cf4c4ebb4ebe31b2550e8bdf3bd21b99753851` for `convaiinnovations/laya` (sdist `laya/revisions.py`). That id is an upstream package revision. It is not a commit in this repo. This spike does not use that commit. It loads the local S1 directory.

## Question set

`questions.json` is the fixed set.

- `s1-demo` uses the state and the noul question from the S1 result.
- `readme-quickstart` uses the state and the three questions from the laya 0.5.7 README quickstart.
- `login-error` is one short state with one choice, one noul, and one score.

The file names the S1 revision and the S1 weight hash. The runner rejects a different revision before it loads the weights.

## Tolerance

Phase 3 Q27 does not set a number. `tolerance.json` sets absolute tolerance `0.001` and marks it PROPOSED. The source is the laya 0.5.7 ONNX check: `tests/test_onnx.py` uses `atol=1e-3` and `rtol=1e-3` on probabilities, and `export_onnx.verify_batch_dynamic` ships `atol=1e-3`. Those checks compare ONNX with PyTorch. This spike uses the absolute value only.

A check passes when the absolute difference is less than or equal to `0.001`.

The gates are:

- Choice: the key lists match. Each probability is within the tolerance. The choice key is the first maximum rust probability. A tie keeps the lowest index.
- Score: the key lists match. Each probability is within the tolerance. The expected score is the sum of index times probability. That score is within the tolerance.
- Noul: rust P(true) is probability index 1. It is within the tolerance of the published `noul`. The public noul object does not include the false probability.
- `act_probability` is within the tolerance.
The overall result fails if any gated check fails.

`confidence_entropy_v1` is recorded. It is not a gate. `key_order`, `answer_confidence`, `elapsed_ms`, `vm_hwm_kib`, and `input_tokens` are recorded. They are not gates.

## S1 candle record

`s1-recorded.json` copies the S1 candle numbers for `s1-demo`. The absolute tolerance for that check is `1e-6`. `input_tokens` must equal 41. This check asks whether this runner still prints the recorded candle answer. It is separate from the Python gate. The overall result fails if this check fails.

## Reference call

The container loads `laya.Agent` on the local directory with `device="cpu"` and `vegaml=False`. It passes the weight hash as `expected_sha256`. It calls `predict` once per item. It sets `HF_HUB_OFFLINE=1`, `TRANSFORMERS_OFFLINE=1`, and `HF_HUB_DISABLE_TELEMETRY=1`.

The sdist `laya/agent.py` rounds published probabilities, `noul`, `score`, `confidence`, and `act_probability` to 4 decimal places. The parity gate subtracts the rust raw value from the published probability, `noul`, `score`, and `act_probability`. Confidence is not in the parity gate.

The sdist uses two confidence formulas. `confidence_from_probs` is 1 minus the normalized entropy. The clamp before the log is `1e-12`. Choice and score publish that value in `confidence`. Noul publishes `max(P(true), 1 - P(true))` in `confidence`. The rust measure is `confidence_entropy_v1`. It is `1 - H(p) / ln(k)` for every question type. The clamp before the log is `1e-12`. Its thresholds are not the same as Laya's. Confidence is not in the parity gate. The compare record names the column `confidence_entropy_v1` and carries the note "intentional difference, owner decision B".

**Selected option (not the team pick).** Zachary selected the card outcome 'keep the Rust entropy formula, gate parity on probabilities only'. The card was at 5:02:49 PM CT (options listed at 5:02:46 PM CT). The team pick was option A, 'Match Python exactly'. Zachary typed no words about this decision.

## Team detail

The team named the measure `confidence_entropy_v1`. The team set the clamp at `1e-12` before the log. The team put confidence in a separate column. The column note is "intentional difference, owner decision B". The team kept the PROPOSED absolute tolerance at `0.001`. Zachary did not choose these.

The package publishes `action.act_probability` as the first act-class probability. The rust field is the first softmax value of the act head.

The pinned revision has no `model.onnx` (S1 result). This spike does not install the `onnx` extra.

## Key order

The compare tool pairs choice and score probabilities by key. A different list order does not fail the gate. The record `key_order` stores both orders. It is not a gate.

`serde_json` uses `preserve_order`. The runner keeps the question-file key order. That is the order Python keeps. The prompt option order follows that key order.

## Rust runner

The candle math is the S1 runner. One runner check changed. The old check required 2 option markers. The new check requires one marker per rendered option. The demo question still has 2 options.

Each rust question loads the checkpoint again. `elapsed_ms` includes that load. The value is not a gate.

The process uses the default thread counts. The script does not set `OMP_NUM_THREADS`.

## Container

`run-offline.sh` checks the wheel hashes. It always calls `sudo podman`. The engine runs rootful. That is a limit (PR9-2). The script does not remove sudo. It does not try a second store. Rootless `podman load` drops the registry manifest digest, so the pin in `pins/base-image.txt` is in the root store. It builds the image with `--network none`. It runs the container with `--network none`. The scripts use `bash`. `/bin/sh` on this host rejects `set -o pipefail`. The entrypoint uses `set -o pipefail`, so a failed `sha256sum -c` stops the run. The entrypoint removes its temporary model copy when the shell exits. The entrypoint tries a TCP connect to `1.1.1.1` port 443. An open connect stops the run. The entrypoint then checks `pins/checkpoint.sha256`. It copies the model to a writable directory so a package rewrite cannot change the pinned files. It runs the candle binary, then the Python package, then `compare.py`.

The weight fetch used the S1 fetch script once, before this measurement. The wheel download used the network once, before this measurement. The scored run does not use the network.

## Open limits

- S-1: The same-order check is recorded. It is not a gate. A different key order does not fail the run.
- S-2: The stamp records the git sha and the binary sha256. The binary is a host build copied into the image. The image id is a local podman id. This log does not prove a reproducible build of those bytes from that sha.

## What this design does not decide

- It does not accept Laya as a shipped module.
- It does not add a product sidecar.
- It does not move the PROPOSED tolerance to an accepted number. An owner does that.
