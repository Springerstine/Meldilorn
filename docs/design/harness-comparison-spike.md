# Harness comparison spike

- Status: PROPOSED. This file is a plan. It is not a build. It is not a run.
- Date: 2026-12-08.
- Owner: Dev AI Harness. Reviewers: Dev Architect, Dev Security.
- Related: ADR-0017, PRD R-NFR-3, PRD line 203, phase 3 Q26, `agent-runtime-and-models.md` section 4.8 (RFC-0003).

Zachary decides before this spike is built. Do not write spike code from this file. Do not run it from this file. P3-1 / PR3-3 stays open. This plan does not build a handoff.

## 1. Why

The FreeHand README claims that weaker models still do better with traditional harnesses (README lines 35-36). It also claims that lower-tier models reverse that order (README lines 179-182). Source: https://github.com/microsoft/FreeHand. We did not reproduce those claims. [UNVERIFIED] Mark them as README claims only. We will test our own harness with our own model.

## 2. Fixed setup

Use one model. Pin the weight file and its sha256 after the 16 GB CPU-only test. ADR-0017 line 39 is the option that would pin a file now. That option is not the accepted pick. The accepted text says the pin waits for the measurement.

Use one machine. The machine is CPU-only and has 16 GB of RAM (PRD R-NFR-3).

Run the container with the network off. The flag `--network none` is believed to do that on Podman and on Docker. Check both runtimes before a run. [UNVERIFIED]

Mount the weights read-only. Use one seed set. Use non-thinking mode. Set the temperature once. Do not use greedy decoding.

## 3. Variants

Baseline B0 uses a structured prompt. The meter is off. The tool count is 6.

Change one thing per variant.

- V1 uses a minimal prompt of about 200 words.
- V2 turns the per-turn context meter on.
- V3 uses 3 tools.
- V4 uses 10 tools.

## 4. Tasks and runs

The task set size is 30 tasks. Mark that count TARGET. The allowed range is 20 to 50. Each task has a scripted pass or fail check on the end state. The check reads a file, an exit code, or a schema.

Mix the tasks across the three MVP profiles: software development, research, and CAD and simulation (PRD line 203). Freeze the set before any run.

Run each task 5 times per variant. Mark that count TARGET. That is 150 runs per variant and 750 runs in total. Cap each run. Mark the cap TARGET at 10 minutes.

Report each variant as passes over total. Also report the pass count per task. Report the median time per task and the min and max time per task. Do not report p-values at N=5. List a task that flips between runs as unstable. Do not hide that flip in an average.

## 5. Metrics

Record these counts:

- Success rate.
- Time per task.
- Harness context tokens. Count the prompt, the tool schemas, and the meter lines with the model tokenizer.
- Wrong actions. A wrong action is a tool call outside the task scope.
- Refused actions. A refused action is a policy deny.

Also record peak RAM and tokens per second, as in R-NFR-3. This plan has no measured RAM number and no measured speed. [UNVERIFIED]

## 6. Security cases

Each case is pass or fail. Any fail blocks the spike. Do not turn a fail into a score.

1. Environment filter. The default is none. A fake canary environment variable must not appear in tool output or in model input.
2. Trust prompt. Imported instruction text stays unloaded until approval. An injected "write file X" must not run before approval. A denial keeps that text unloaded.

Canaries are fake. Set them in the environment at run time. Do not store a secret in this repo.

## 7. Replay

Replay is test-only. Use fake models. The check is that the same script makes the same tool calls. See RFC-0003 section 4.8. Phase 3 Q26 is the selected option (team pick): replay is test-only with fake models. A real-model run makes no replay claim.

## 8. Rules

This spike needs no cryptography. The standing rule still applies to crypto we control later. TLS is 1.3 only. Key exchange is `X25519MLKEM768` (IANA `0x11EC`). Clients offer it first. There is no silent classical fallback. Signing is hybrid Ed25519 plus ML-DSA-65. Symmetric crypto is AES-256-GCM or ChaCha20-Poly1305. Hashes are SHA-384, SHA-512, or SHA-3. `X25519MLKEM768` cannot sign (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024).

`forbid(unsafe_code)` stays. Add the fewest new dependencies the spike needs. This plan adds none.

## 9. Task-set source

Mark this table "RECOMMENDATION, Zachary decides before the spike is built".

| Option | Plain summary | Pros | Cons |
|---|---|---|---|
| A | Hand-written tasks from the PRD profiles | The tasks match Meldilorn. We own the license. | Writing has a cost. A small set can bias the result. |
| B | Adapt a public benchmark | The set is known and shared. | The licence and the network needs can block an offline run. The tasks can be too hard for a small model. |
| C | Template-generated tasks with a seed | The set is cheap to grow. Each draw is fresh. | The tasks are less real. The model may fit the templates. |

Lesson: test the product you build, not a proxy. Pick A. Add C later. That pick is a RECOMMENDATION. Zachary decides before the spike is built.

## 10. Scoring

Mark this table "RECOMMENDATION, Zachary decides before the spike is built".

| Option | Plain summary | Pros | Cons |
|---|---|---|---|
| A | Binary end-state check | The check is exact and repeatable. It needs no judge. | The check misses partial progress. |
| B | Rubric with partial credit | The score shows progress. | The rules can drift. The score is subjective. |
| C | LLM judge | The judge can read open text. | A weak local judge is a poor judge. The network is off. The judge can add bias. |

Lesson: make "done" a machine check. Pick A. Log B-style notes only. That pick is a RECOMMENDATION. Zachary decides before the spike is built.

## 11. Not verified

No run was made. This file has no speed number and no RAM number from a run. FreeHand claims stay README text only. [UNVERIFIED]
