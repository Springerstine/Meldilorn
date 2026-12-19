# ADR-0022: Looped transformer runtime

- Status: ACCEPTED (2026-12-18)
- Date: 2026-12-18
- Owner: Dev AI Harness. Reviewers: Dev Architect, Dev Security.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0004, ADR-0006, ADR-0017. `../design/agent-runtime-and-models.md`.
- Zachary Springer selected Option A on 2026-12-18 at 6:25 AM CT. The pick is an owner chat decision. It is not a quotation of the label text.

## Context and problem

ADR-0006 keeps a Rust microkernel and hexagonal ports. ADR-0004 keeps a graph shell and agent-loop nodes. ADR-0017 keeps `DecisionModelPort` for a Laya-type classifier. The local generation role is still open. A looped transformer repeats a block of layers. The product can put that model behind `LocalModelPort`. It must not drop the typed decision port. It must not redraw the graph or the approval pauses. No weight file is pinned. The 16 GB CPU-only gate in ADR-0017 still applies.

## Decision drivers

- Keep `DecisionModelPort` and `LocalModelPort` as two ports.
- Keep the graph, the agent-loop nodes, and the approval pauses (ADR-0004).
- Let a profile set a per-step loop depth without a new schema version.
- Fail closed when an adapter cannot apply that depth on one request.
- Do not send an unverified JSON field to Ollama or llama.cpp.
- Do not pin a weight file before the 16 GB CPU-only record exists.

## Options

### Option A: Looped transformer behind `LocalModelPort`

**Plain summary:** Keep ADR-0006, ADR-0004, and `DecisionModelPort` (Laya). Target a looped transformer behind `LocalModelPort`. The profile may set a per-step loop depth. Ship the ADR, the design notes, and the Rust port changes together.
- Pros: The outer run, the pauses, and the Laya port stay put. The generation role can change behind one port. Old profiles still load.
- Cons: Today's local adapters do not apply a per-request depth. A set depth fails closed until an adapter has a verified request field. The weight file is still unpinned.

### Option B: One looped transformer for every local role

**Plain summary:** Replace the Laya decision model and the local LLM with one looped transformer.
- Pros: One local model to install.
- Cons: The typed `DecisionModelPort` goes away. ADR-0017 and PRD R-MDL-3 keep a typed decision result. This option drops that result shape. Rejected.

### Option C: Replace the graph shell

**Plain summary:** Drop ADR-0004 and rebuild the run around the looped model.
- Pros: The model loop and the run loop would share one story.
- Cons: The visual workflow and the approval pauses would need a new design. ADR-0004 already gives pause points. This option reworks that shell. Rejected.

## Decision outcome

**Option A.**

**Zachary's pick (2026-12-18, 6:25 AM CT, source Zachary Springer):** Option A — keep ADR-0006 (Rust microkernel + hexagonal ports), ADR-0004 (graph shell + agent-loop nodes), and `DecisionModelPort` (Laya); target a looped transformer behind `LocalModelPort` with configurable per-step loop depth; ship ADRs/docs and Rust port/profile changes together.

`LoopDepth` is a `u8` in the closed range 1 to 8. `LoopDepth::new` returns `None` for 0 and for 9. `ModelRef` and `LocalTarget` store `Option<LoopDepth>`. `None` means the runtime default. A profile file stays at `schema_version` 0. The codec accepts `modules.model` keys `kind` and `name`, or `kind`, `loop_depth`, and `name`. It rejects any other key. It omits `loop_depth` on write when the value is absent. An old profile and an old bundle load as `None`.

An adapter reports `supports_per_request_loop_depth`. The default is false. When the caller sets a depth and the adapter returns false, the call returns `ClientError::LoopDepthUnsupported` before any HTTP request. The fallback does not run. The client does not put an unverified depth field on the wire. A fallback runs only for `ClientError::Unreachable`. The fallback always uses `None`. That value is the runtime default. A successful call with no requested depth reports `LoopDepthStatus::RuntimeDefault`. A test adapter that reports support may report `LoopDepthStatus::Applied`.

No weight file is pinned. The pin waits for a 16 GB CPU-only benchmark. That record must include peak RAM, tokens per second, tool-call validity, and loop depth.

### Shortlist (2026-12-18)

This list is the verified shortlist for that benchmark. It is not a pin.

Test candidates:

- `Nanbeige/Nanbeige4.3-3B`. Apache-2.0. 2 loops. About 2.79 GB at Q4_K_M. Supported on stock llama.cpp master. Card: https://huggingface.co/Nanbeige/Nanbeige4.3-3B. The master loader is https://github.com/ggml-org/llama.cpp/blob/master/src/models/nanbeige.cpp.
- `Nanbeige/Nanbeige4.2-3B`. Apache-2.0. 2 loops. About 2.57 GB at Q4. Card: https://huggingface.co/Nanbeige/Nanbeige4.2-3B.
- `XHToken/Spark-X2.6-4B`. Apache-2.0. The card lists 4,112,079,360 BF16 parameters. No weight is pinned. Card: https://huggingface.co/XHToken/Spark-X2.6-4B. Official GGUF: https://huggingface.co/XHToken/Spark-X2.6-4B-GGUF. The llama.cpp loader name is `spark2_5`. The file is https://github.com/ggml-org/llama.cpp/blob/master/src/models/spark2-5.cpp. On Dec 19 the owner saw llama-server b13509 load its 36 layers. That observation is not a pin.

On a 16 GiB CPU-only host, start `llama-server` with `--ctx-size 8192` and `--parallel 1`. `--ctx-size` defaults to 0, which loads the model context. On Dec 19 the owner saw an unbounded model context default, from 262K to 1M tokens, OOM-kill `llama-server` on a 15 to 16 GiB host. The owner observed about 12.15 GiB anon-rss. That number is one live observation. It is not a product target.

Start every candidate with `--reasoning off`. That flag turns thinking off. `--chat-template-kwargs` with `{"enable_thinking": false}` is deprecated. `--reasoning-format` does not turn thinking off. It chooses how thought tags are returned. The server README documents both flags: https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md.

Watchlist only:

- `ByteDance/Ouro-1.4B`. About 0.90 GB at Q4. Card: https://huggingface.co/ByteDance/Ouro-1.4B.
- `ByteDance/Ouro-2.6B`. About 1.65 GB at Q4. Card: https://huggingface.co/ByteDance/Ouro-2.6B.
- Both cards use Apache-2.0. The Ouro-1.4B card says the model is for research purposes. Ouro is not merged in llama.cpp pull request https://github.com/ggml-org/llama.cpp/pull/29823, Ollama issue https://github.com/ollama/ollama/issues/14252, or Candle issue https://github.com/huggingface/candle/issues/3659.

Excluded:

- `tomg-group-umd/huginn-0125`. No stock GGUF runtime. Card: https://huggingface.co/tomg-group-umd/huginn-0125.
- `Inkling-2-Mini`. About 26B stored. That size is too large for a comfortable 16 GB floor. Card: https://huggingface.co/thinkingmachines/Inkling-2-Mini.

A future llama.cpp build may load Ouro. The operator then sets the loop count at process start with `--override-kv`. The server README documents the flag (https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md). Pull request 29823 gives the example `--override-kv ouro.num_loops=int:N`. That flag is a launch argument. This port does not send it as a JSON field.

## Consequences

- Good: Laya, the graph, and the approval pauses stay in place.
- Good: Old profiles load. A bad depth fails closed.
- Bad: The stock local client cannot apply a per-request depth yet.
- Bad: The weight file is still unpinned. LM-2 stays open. This ADR does not change the certificate signature.

## Architecture lesson

Swap the model capability behind its port instead of rewriting the outer orchestration boundary.
