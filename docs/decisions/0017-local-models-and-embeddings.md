# ADR-0017: Local generation model and embeddings

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev AI Harness. Reviewers: Dev Data, Dev Architect.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0003, ADR-0004, ADR-0022. Phase 3 Q15 and Q17. PRD R-MDL-3, R-NFR-3. `../design/agent-runtime-and-models.md`. `../design/data-and-memory.md`.
- **Own words** (2026-12-05, 1:23:59 PM CT): "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm".
- **Selected option (not the team pick).** "Record roles only, pick model after test".

## Context and problem

The hardware floor is a CPU-only computer with 16 GB of RAM (PRD R-NFR-3). The local weight files were not chosen. Spike S1 loaded one Laya checkpoint and did not finish the Python comparison. Phase 3 Q16 puts knowledge-base retrieval in the first release. The PRD has no requirement id for that retrieval. This ADR does not invent one. Embeddings need a candidate model if retrieval is in that release.

## Decision drivers

- A decision model and a generation model are different ports (`DecisionModelPort` and `ModelPort`).
- Defaults must be able to run on the hardware floor. This ADR claims no measurement.
- Do not name a weight file until a 16 GB CPU-only run records peak RAM, tokens per second, and tool-call validity.
- Offline use stays required. The bake-off for embeddings runs with the network off.
- Store the embedding model id with the vectors.

## Options

### Option A: One local model for every job

**Plain summary:** One LLM classifies, writes, and calls tools.
- Pros: One download. One server.
- Cons: PRD R-MDL-3 keeps a decision model that returns a typed answer, not chat text. One chat model does not fill that port.

### Option B: Laya-type model plus a lightweight LLM

**Plain summary:** A Laya-type decision model is the classifier and orchestrator (R-MDL-3). A lightweight open-source LLM does generation and tool calls.
- Pros: Each port keeps its result shape.
- Cons: Two roles to install. S1 is INCONCLUSIVE. The product does not ship Laya until S1b records a comparison. The LLM is not chosen yet.

### Option C: Name a weight file now

**Plain summary:** Pin a GGUF file and a hash in this ADR.
- Pros: The next slice has bytes to download.
- Cons: No 16 GB CPU-only measurement exists. Peak RAM, tokens per second, and tool-call validity are unknown. A named file would invent a result.

### Option D: Embedding candidates, bake-off before a default

**Plain summary:** The default candidate is `nomic-embed-text-v1.5`. The fallback name is `bge-small`. A bake-off on the owner's docs runs with the network off. The store saves the model id with the vectors.
- Pros: The Hub card for `nomic-ai/nomic-embed-text-v1.5` reports `license: apache-2.0` (https://huggingface.co/nomic-ai/nomic-embed-text-v1.5). A stored model id stops a silent mix of vector spaces.
- Cons: `bge-small` is team detail. Zachary did not write that name. He did not name a Hub repo. `BAAI/bge-small-en-v1.5` reports `license: mit` (https://huggingface.co/BAAI/bge-small-en-v1.5). This ADR does not treat that repo as the pick. The exact fallback id stays open. No dimension and no score are claimed.

### Option E: No embeddings until a later release

**Plain summary:** Leave retrieval out of the first release.
- Pros: No model choice yet.
- Cons: Phase 3 Q16 says retrieval is in the first release. This option conflicts with that decision. It is not the pick.

## Decision outcome

**Option B and Option D. Option C and Option E are not the pick.**

**Own words (phase 3 Q15, 2026-12-05, 1:23:59 PM CT).** "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm".

**Selected option (not the team pick).** "Record roles only, pick model after test".

The embedding default candidate is `nomic-embed-text-v1.5`. The fallback name is `bge-small`. The bake-off uses the owner's docs with the network off. The store keeps the model id with the vectors. The exact `bge-small` Hub id is not in the decision.

S1b compares the Python package and the Rust Candle output before a product Laya adapter. That spike is a separate change. This ADR does not start it.

## Consequences

- Good: The two ports keep two model roles.
- Good: The floor stays a measurement, not a slogan.
- Bad: P3-5 still cannot pin a file.
- Bad: Retrieval is in the first release, and the PRD has no requirement id for it.
- Bad: `bge-small` is a name, not a repo id.

## Architecture lesson

Split the classifier from the generator. Name candidates only. Pin a weight file after a measurement on the hardware floor. Store the embedding model id beside the vectors so a later model cannot read old vectors by accident.

## Update (2026-12-18)

ADR-0022 records the local LLM role. That role is a looped transformer behind `LocalModelPort`. This ADR still keeps `DecisionModelPort` for Laya. This ADR still requires a 16 GB CPU-only measurement before a weight pin. The measurement records peak RAM, tokens per second, and tool-call validity. ADR-0022 adds loop depth to that record. This ADR still names no weight file.

## Team detail

Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. The 16 GB test records peak RAM, tokens per second, and tool-call validity on a CPU-only machine with 16 GB of RAM (PRD R-NFR-3). This ADR names no weight file. R-MDL-3 is the decision-model port. That mapping is Team detail. He did not choose the names below.

- Qwen3-4B. Quantization label Q4_K_M. https://huggingface.co/Qwen/Qwen3-4B. The Hub card checked for the first draft reported Apache-2.0. That license note is Team detail.
- Qwen2.5-1.5B. https://huggingface.co/Qwen/Qwen2.5-1.5B. The same draft reported Apache-2.0. That license note is Team detail.
- Qwen3-8B was on the same draft list. https://huggingface.co/Qwen/Qwen3-8B. He did not choose that name.
- Qwen4: named by Zachary. Verified 2026-12-08: the only open model is Qwen/Qwen4-35B-A3B (35B total, 3B active, Apache-2.0, 1,048,576-token context, HF createdAt 2026-12-03). Smallest quant found is third-party unsloth UD-IQ1_S at 21.3 GB. Does not fit the 16 GB CPU-only target, so it is not a test candidate. Sources: https://github.com/QwenLM/Qwen4, https://huggingface.co/Qwen/Qwen4-35B-A3B.

Q4_K_M is a quantization label. It is not a file name. He did not choose it.

## Q15 and Q17 labels (2026-12-05)

**Own words (Q15, 2026-12-05, 1:23:59 PM CT):** "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm".

**Selected option (not the team pick), Q15:** "Record roles only, pick model after test".

**Team detail, Q15:** Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. Qwen3-4B, Qwen2.5-1.5B, Qwen3-8B, Q4_K_M, and Apache-2.0. He did not choose these names. Qwen4: named by Zachary. Verified 2026-12-08: the only open model is Qwen/Qwen4-35B-A3B (35B total, 3B active, Apache-2.0, 1,048,576-token context, HF createdAt 2026-12-03). Smallest quant found is third-party unsloth UD-IQ1_S at 21.3 GB. Does not fit the 16 GB CPU-only target, so it is not a test candidate. Sources: https://github.com/QwenLM/Qwen4, https://huggingface.co/Qwen/Qwen4-35B-A3B. Names stay team detail. They are not the default pick.

**Selected option (team pick), Q17:** `nomic-embed-text-v1.5` is the default candidate. `bge-small` is the fallback. Run a network-off bake-off on the owner's docs. Store the model id with the vectors.

**Pros:**
- The decision model and the chat model stay distinct.
- The file pin waits for a real measurement.
- Vectors remember which model built them.

**Cons:**
- S1 is still INCONCLUSIVE.
- The fallback embedding id is not exact.
- Retrieval has no PRD requirement id.

**Architecture lesson (to explain to an employer):**
> I refused to pin a model file before a measurement on the smallest machine we support. I kept a small decision model for labels and a separate generator for text and tool calls. Embedding rows store the model id so a future model cannot reuse old vectors.
