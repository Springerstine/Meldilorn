# Result: Spike S1b, Laya parity

- Result: **PASS.** `python_parity` is pass. `s1_recorded` is pass. `overall` is pass.
- The gate is the probability values. The absolute tolerance stays `0.001`. The status stays PROPOSED.
- A gated check passes when the absolute difference is less than or equal to `0.001`.
- Confidence is not a gate. The column name is `confidence_entropy_v1`. The note is "intentional difference, owner decision B".
- **Selected option (not the team pick).** Zachary selected the card outcome 'keep the Rust entropy formula, gate parity on probabilities only'. Source: Dev Tech Lead transcript 65e1fda1-282c-424b-9652-cf5208c17f83, card at 5:02:49 PM CST (options listed at 5:02:46 PM CST). The team pick was option A, 'Match Python exactly'. Zachary typed no words about this decision.
- The same probabilities failed under the gate that was originally locked. That gate required confidence within `0.001`. The noul confidence gaps are 0.37173138504028325, 0.4111771502494812, and 0.42363530836105345. Those gaps fail `0.001`. The PASS comes from the gate change in decision B. Confidence is no longer a gate.
- The largest gated probability gap in this run is `4.546289443974061e-05` on `s1-demo` / `billing` / `noul`.

## Stamp

The logs start with this stamp. The git sha is the code that ran. The log commit comes after this run.

```text
git_sha=942c382cd0ad5ede92d4de8c123cb47900f90452
binary_sha256=a45bd2b4c97aa7e46e624e4de1e05ce3cafb16a95ae6f839929b1702cdf5f203
image_id=9fc89f73b015a5a44bc2fc4bcd4e4e43171567356892525f8174accd044ab1a7
base_image=docker.io/library/python:3.12-slim@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016
started_utc=2026-12-05T23:54:40Z
rustc=rustc 1.100.1 (20ddd0171 2026-11-25)
cargo=cargo 1.100.1 (3acc79c0c 2026-11-05)
podman=podman version 4.9.3
container_python=3.12.16
network_check=closed OSError: [Errno 101] Network is unreachable
compare_exit=0
```

`logs/run.txt` starts with `git_sha`. The JSON files start with a `stamp` object. `container_python` is in that object.

## How this was measured

The code commit is `942c382cd0ad5ede92d4de8c123cb47900f90452`. The work tree was clean. The release binary was built with `CXX=g++-13 cargo build --release -p spike-s1-laya`.

Host command:

```text
spikes/s1b-laya-parity/run-offline.sh /tmp/s1b-model /tmp/s1b-out3 /tmp/s1b-wheels
```

The script checked 45 wheel hashes and printed `wheel hashes ok: 45`. It always calls `sudo podman`. The engine runs rootful. That is a limit (PR9-2). The script does not remove sudo. The build and the run used `--network none`. Pip used the local wheels with `--no-index --require-hashes`.

Inside the container, the TCP connect to `1.1.1.1` port 443 failed with `Network is unreachable`. `sha256sum -c` printed OK for the six checkpoint files. `set -o pipefail` is on, so a failed checksum stops the run. Python printed `wrote /out/python.json version 0.5.7`. The load printed the temperature warning for `choice:11+` (`0.10058280825614929` replaced by `0.5`). This question set has no 11-option choice.

The files are:

- `spikes/s1b-laya-parity/logs/run.txt`
- `spikes/s1b-laya-parity/logs/stamp.txt`
- `spikes/s1b-laya-parity/logs/rust.json`
- `spikes/s1b-laya-parity/logs/python.json`
- `spikes/s1b-laya-parity/logs/parity.json`

## Probability gate

Choice and score probabilities are paired by key. The prompt order matches on both department rows. Keys are `billing`, `technical`, `other` for `readme-quickstart` / `department`, and `billing`, `technical` for `login-error` / `department`.

| Item | Question | Check | Absolute gap | Gate |
|---|---|---|---|---|
| s1-demo | billing | noul | 4.546289443974061e-05 | pass |
| readme-quickstart | department | probability:billing | 1.5879631042436948e-05 | pass |
| readme-quickstart | department | probability:technical | 2.5307379662990737e-05 | pass |
| readme-quickstart | department | probability:other | 9.360693395138106e-06 | pass |
| readme-quickstart | urgency | probability:0 | 4.018700122836172e-06 | pass |
| readme-quickstart | urgency | probability:1 | 2.3177266120916196e-05 | pass |
| readme-quickstart | urgency | probability:2 | 2.717361450199629e-05 | pass |
| readme-quickstart | churn_risk | noul | 1.794910430907848e-05 | pass |
| login-error | department | probability:billing | 4.440815448761293e-05 | pass |
| login-error | department | probability:technical | 4.4393253326391324e-05 | pass |
| login-error | outage | noul | 4.1659259796156256e-05 | pass |
| login-error | severity | probability:0 | 2.753763198853898e-05 | pass |
| login-error | severity | probability:1 | 2.753763198848347e-05 | pass |

`act_probability` is 1.0 on both sides for every row. The absolute difference is 0.0. That check stays inside the same `0.001` limit. `s1_recorded` is pass. Every recorded absolute difference is 0.0. `input_tokens` is 41.

## Confidence column

The measure name is `confidence_entropy_v1`. It is `1 - H(p) / ln(k)`. Each probability is clamped to at least `1e-12` before the log. Thresholds for this measure are not the same as Laya's.

Python `noul` confidence is `max(P(true), 1 - P(true))` rounded to 4 decimal places. The column records the absolute gap. It does not gate the result. The note is "intentional difference, owner decision B".

| Item | Question | Rust `confidence_entropy_v1` | Python confidence | Absolute gap |
|---|---|---|---|---|
| s1-demo | billing | 0.5270686149597168 | 0.8988 | 0.37173138504028325 |
| readme-quickstart | churn_risk | 0.4678228497505188 | 0.879 | 0.4111771502494812 |
| login-error | outage | 0.44846469163894653 | 0.8721 | 0.42363530836105345 |

## Team detail

The team named the measure `confidence_entropy_v1`. The team set the clamp at `1e-12` before the log. The team put confidence in a separate column. The column note is "intentional difference, owner decision B". Zachary did not choose these.

## Open limits

- S-1: The same-order check is recorded. It is not a gate. A different key order does not fail the run.
- S-2: The stamp records the git sha and the binary sha256. The binary is a host build copied into the image. The image id is a local podman id. This log does not prove a reproducible build of those bytes from that sha.

## What this result does not say

- It does not accept Laya as a product module.
- It does not move the tolerance out of PROPOSED.
- It does not treat `confidence_entropy_v1` as a Laya threshold.
