# ADR-0024: Math research module

- Status: ACCEPTED (2026-12-28)
- Accepted by Zachary Springer, Dec 28, 2026 6:35 PM ET (Dev Tech Lead chat).
- Date: 2026-12-28
- Owner: Dev Architect. Suggested reviewers: Dev AI Harness, Dev Security, Dev Data.
- Format: MADR (https://adr.github.io/madr/)
- Repo read: `Springerstine/Meldilorn` `main` at `78a9df7fc9cd61d3b55ec6fe7d2e27e99c23be38`.
- Related: ADR-0001, ADR-0004, ADR-0006, ADR-0008, ADR-0014, ADR-0016, ADR-0017, ADR-0022, ADR-0023.
- Tags: **KNOWN** = read in a cited source. **BELIEVED** = our inference. **TBD** = not decided. **UNVERIFIED** = not confirmed.

## 1. Context and problem

Zachary wants a module that helps math research. The model proposes lemmas and proofs. Lean 4 with Mathlib checks them. The errors go back to the model. The module keeps proof state and memory. It keeps an auditable record of what the model did.

Target uses:
1. Turn large machine proofs into proofs that humans can read.
2. Attack open lemmas.

### 1.1 Context claims and what each source says

| Claim | Result | Source and words |
|---|---|---|
| A Lean proof of the Riemann Hypothesis (RH) was posted on Nov 20, 2026 by Alpöge (Anthropic). | KNOWN | Science, Nov 30, 2026: "Alpöge's 20 November unveiling of the proof". The proof "was written in Lean". https://www.science.org/content/article/inside-global-effort-make-sense-ai-s-massive-riemann-proof |
| The proof had ~17M lines. | KNOWN | Science headline: "verify and prune its 17 million lines of code". |
| It was later cut to ~100k lines. | UNVERIFIED | Science says: "On 25 November, Anthropic's Luke Sernau released a new version of the proof that slashed its length to just 300,000 lines". No source we read says ~100k. |
| The Nature article confirms these facts. | UNVERIFIED | https://www.nature.com/articles/d41586-026-03812-7 returned HTTP 503 to WebFetch and to curl. The archived copy did not load. |
| Clay still lists RH as "Active". | KNOWN | https://www.claymath.org/millennium-problems/ lists "Riemann Hypothesis" under the heading "Active problems". |

The design does not depend on these claims. They only show why the two target uses matter. Science also says the goal of the community work was "making it easy for human mathematicians to digest the proof". This supports target use 1.

### 1.2 Existing architecture (KNOWN, at `78a9df7f`)

- ADR-0006: "Microkernel outside, hexagonal inside". Ports are Rust traits. Named ports include `ModelPort`, `DecisionModelPort`, `ToolPort`, `MemoryPort`, `WorkflowEnginePort`, `SandboxPort` (`docs/decisions/0006-application-architecture.md:7,56-64`).
- ADR-0001 and ADR-0016: MCP is the protocol for tools. JSON-RPC 2.0 over stdio is the protocol for other module types (`docs/decisions/0016-module-protocol-and-schemas.md:9,58`).
- ADR-0008: tiered sandbox behind `SandboxPort`. The container tier is for modules that need native code, a GPU, or Python (`docs/decisions/0008-sandbox-backends.md:100`).
- Container tier on `main`: `app/meldi-core/src/container.rs:5-7` says "No checked-fd handoff exists... It does not spawn a runtime." There are no open pull requests. The Meldilorn Project builds the container tier and the JSON-RPC stdio module host now (requester statement; not visible on `main`). This ADR treats both as **TBD dependencies**.
- ADR-0004: graph shell with agent-loop steps (`docs/decisions/0004-orchestration-model.md:7`). `WorkflowNode` has a `budget` (`app/meldi-core/src/workflow.rs:8-13`).
- Model ports in code: `LocalModelPort` (`app/meldi-core/src/model.rs:255`) and `HostedModelPort` (`app/meldi-core/src/hosted.rs:41`). `DecisionModelPort` and `ModelPort` appear in docs only. A code search for them in Rust files found 0 hits.
- ADR-0023: keys in `meldi-keystore`; key names are provider and profile, such as `openai/home`; hosted model is a new model kind; Bedrock later; refuse a hosted call when the provider lacks `X25519MLKEM768`; offline-only profiles refuse hosted calls (`docs/decisions/0023-hosted-model-key-store.md:49,55-67`).
- Memory: `MemoryPort` with modes `None`, `Session`, `LongTerm` (`app/meldi-core/src/memory/mod.rs:13-27`). Session notes are not saved (`docs/design/data-and-memory.md:28`).
- Audit: `AuditPort::append` (`app/meldi-core/src/safety.rs:458-460`). `AuditRow` holds ids, outcome, action, and byte counts (`safety.rs:120-132`). It holds no content hashes.
- Testkit: `meldi-core` feature `testkit`, off by default (`app/meldi-core/Cargo.toml:11-18`). It is an in-process contract suite (`app/meldi-core/src/testkit.rs:3`).
- `meldi-core` "does not spawn a runtime" (`app/meldi-core/src/lib.rs:16`).

## 2. Decision drivers

- Must: only a Lean-checked result counts as "proved". Model text is untrusted.
- Must: the Lean check runs with no network.
- Must: every network path follows the PQ rule and fails closed.
- Must: `meldi-core` stays small and does not spawn processes.
- Must: an auditable record of each model action.
- Should: fit the container tier and the JSON-RPC stdio host when they land.
- Should: work offline with a local model.
- Should: be easy to explain to a learner.

## 3. Module boundary and ports

### 3.1 Choice A: where the module runs

| Option | Pros | Cons |
|---|---|---|
| A1. Built-in Rust crate in the core process; it drives Lean in a container through `SandboxPort`. | Fast to start. No new protocol. | Puts Lean process control near the core. `meldi-core` does not spawn a runtime today. Harder to swap. |
| A2. Out-of-process module in the container tier, reached over JSON-RPC 2.0 stdio (ADR-0016). The module holds the proof loop and starts Lean inside its own container. | Matches ADR-0001 and ADR-0016. Lean and model-written code stay behind the container fence. The core only routes calls and checks grants. | Needs the container tier and the JSON-RPC host, which are not on `main`. |
| A3. Lean checker as an MCP tool server; the loop stays in the workflow engine. | Reuses MCP tools. Other profiles can call the checker. | MCP is for tools (ADR-0016). Proof state, budgets, and the audit record would spread across the engine. |

**Recommendation: A2.** Offer the checker also as an MCP tool later (A3 as an extra), so other profiles can check a Lean file. The module manifest declares: files (read-only toolchain and Mathlib, one writable work folder), network: none at check time, shell: only the Lean binaries, secrets: none.

New ports (PROPOSED names, TBD):
- `ProofCheckerPort`: `check(candidate) -> CheckResult`. Adapters: Lean in the container; a fake for tests.
- `ProofStorePort`: save and load proof state, lemma graph, and attempts.
- `ProofLogPort`: append-only record of model actions and check results.

The module calls models through the core. The core applies `LocalModelPort` or `HostedModelPort`, the offline gate, and the PQ gate. The module never holds a hosted key.

### 3.2 Component diagram

```mermaid
flowchart LR
  subgraph Core["meldi-core (microkernel) [KNOWN]"]
    WF["Workflow graph + agent loop [KNOWN]"]
    POL["PolicyPort / grants [KNOWN]"]
    LM["LocalModelPort [KNOWN]"]
    HM["HostedModelPort + PQ gate [KNOWN]"]
    MEM["MemoryPort [KNOWN]"]
    AUD["AuditPort [KNOWN]"]
    HOST["JSON-RPC stdio module host [TBD]"]
  end
  subgraph Ctr["Container tier: math research module [TBD]"]
    LOOP["Proof-loop controller [TBD]"]
    CHK["ProofCheckerPort -> Lean 4 + Mathlib [TBD]"]
    PS["ProofStorePort [TBD]"]
    LOG["ProofLogPort (append-only) [TBD]"]
  end
  UI["Owner UI"] --> WF
  WF --> HOST
  HOST -- "JSON-RPC 2.0 stdio [KNOWN protocol]" --> LOOP
  LOOP --> CHK
  LOOP --> PS
  LOOP --> LOG
  LOOP -- "model request via host" --> HOST
  HOST --> POL
  POL --> LM
  POL --> HM
  HM -- "TLS 1.3, X25519MLKEM768 only [KNOWN]" --> PROV["Hosted provider"]
  PS -. "summaries" .-> MEM
  LOG -. "row per step" .-> AUD
```

### 3.3 Sequence: one proof-loop iteration

```mermaid
sequenceDiagram
  participant W as Workflow node
  participant H as Module host [TBD]
  participant L as Proof loop [TBD]
  participant M as Model port
  participant C as Lean checker [TBD]
  participant G as Proof log [TBD]
  W->>H: start goal (statement, budget)
  H->>L: JSON-RPC start
  L->>G: log goal + hashes
  L->>H: model request (goal, prior errors)
  H->>M: LocalModelPort or HostedModelPort
  M-->>H: candidate proof (untrusted)
  H-->>L: candidate
  L->>G: log candidate + hash
  L->>C: check candidate (no network)
  C-->>L: errors, or ok + axiom list
  L->>G: log check result + toolchain pin
  alt checked and axioms allowed
    L-->>H: PROVED (check record)
  else budget left
    L->>H: next model request with errors
  else budget spent
    L-->>H: NOT PROVED (reason)
  end
  H-->>W: result
```

## 4. Lean toolchain in the container

KNOWN tool facts:
- `elan` reads the project `lean-toolchain` file and selects that Lean version (https://github.com/leanprover/elan, README).
- Lake is the build system and package manager for Lean 4. `lake env` runs a command in Lake's environment (https://lean-lang.org/doc/reference/latest/Build-Tools-and-Distribution/Lake/).
- Mathlib: "To obtain precompiled `olean` files, run `lake exe cache get`." (https://github.com/leanprover-community/mathlib4, README). The cache can use a custom endpoint through `MATHLIB_CACHE_GET_URL` (mathlib4 `Cache/README.md`).

### 4.1 Choice B: how to pin versions

| Option | Pros | Cons |
|---|---|---|
| B1. Pin `lean-toolchain` and the Mathlib commit in the image. Record both in each check result. | Repeatable checks. Old results stay checkable. | Upgrades are manual. |
| B2. Track Mathlib `master`. | Newest lemmas. | Results drift. A proof can break after an upgrade. |
| B3. Pin per project, chosen by the owner. | Flexible. | More states to test. |

**Recommendation: B1**, with B3 later if owners need it. Build the image with the pinned toolchain and a pre-fetched Mathlib cache. Record the image digest.

### 4.2 Offline Mathlib and no network at check time
- Fetch Mathlib and its cache at image build time only.
- At check time the container runs with network disabled. If a check needs a download, it fails.
- The build-time download is a network path. It must use TLS 1.3 with `X25519MLKEM768`, or fail. Whether the Mathlib cache host and the Lean download host offer `X25519MLKEM768` is **UNVERIFIED**. If they do not, use a local mirror that the project controls, or copy the files in by hand. Do not fall back to a classical group.
- Also pin content hashes of the downloaded files, so a mirror cannot change them unseen. Hash: SHA-384 (allowed by ADR-0023).

### 4.3 Resource limits
- Set CPU, RAM, process count, disk, and wall-time limits per check. Kill the check at the limit and record "timeout" or "out of memory".
- Limit values: **TBD**. We measured no Lean or Mathlib sizes or times. Mathlib cache size on disk: **UNVERIFIED**.
- Model-written Lean code can run meta-programs. Treat it as untrusted code inside the container.

## 5. Proof-loop workflow

Steps:
1. The owner gives a goal: a Lean statement, or a large Lean proof to shorten or explain.
2. The model proposes a lemma or a proof. This text is untrusted.
3. The checker runs Lean on the candidate, with no network.
4. If Lean reports errors, the loop sends the errors and the goal state back to the model.
5. If Lean accepts, the trust checks in section 6 run.
6. Stop when: the goal is PROVED; the step, token, time, or cost budget is spent; the same error repeats N times; or the owner stops the run.

Budgets come from the workflow node budget (ADR-0004; `WorkflowNode.budget`). Default values: **TBD**. Retries: each retry counts against the budget. The loop stores failed attempts, so the model does not repeat them.

For target use 1 (human-readable proofs), add a step that asks the model for an explanation. The explanation is never "proved". Only the Lean result is. A shortened proof counts only if Lean checks the shortened proof.

### 5.1 Choice C: how the module talks to Lean

| Option | Pros | Cons |
|---|---|---|
| C1. CLI batch: write a file, run `lake env lean file.lean`, read exit code and messages. | Simplest. Each check is independent. Easy to audit. Easy to kill on timeout. | Restarts Lean and loads imports each time. No step-by-step tactic state. |
| C2. Lean REPL (`leanprover-community/repl`): JSON on stdin and stdout; keeps environments; supports backtracking by earlier `env` values; can pickle states (https://github.com/leanprover-community/repl, README). | Keeps state between steps. Gives goal states. Good for tactic-by-tactic search. | Long-running process. State can leak between attempts. Tactic mode is marked experimental in its README. |
| C3. LSP, or LeanDojo-style interaction. LeanDojo extracts proof states and interacts with Lean programmatically (https://github.com/lean-dojo/LeanDojo, README). | Rich editor data. LeanDojo gives traces and premises. | LSP is built for editors (https://microsoft.github.io/language-server-protocol/). More moving parts. LeanDojo adds a Python dependency. |

**Recommendation: C1 first.** Add C2 when tactic-level search is needed. Keep the final verdict on a fresh C1 run, whatever method the search uses.

## 6. Trust model

Rule: a result is **PROVED** only when all of these hold:
1. Lean accepts the file with no errors.
2. The file has no `sorry`. `#print axioms` shows no `sorryAx`.
3. The axiom list holds only allowed axioms. The Lean manual names the built-in axioms `propext`, `Classical.choice`, and `Quot.sound`. It shows that `sorry` appears as `sorryAx` and `native_decide` adds its own axiom (https://lean-lang.org/doc/reference/latest/ValidatingProofs/).
4. No `Lean.trustCompiler` axiom (native evaluation). The manual says external checkers cannot check such proofs.
5. The statement that Lean checked is the statement the owner asked for. Compare the theorem statement, not the model's claim.
6. The toolchain and Mathlib pins match the record.

The Lean manual says: if a proof may be malicious, "we recommend always using `comparator`". `comparator` checks a solution against a trusted challenge, and `--paranoid` uses several independent kernels (same page). Model output is untrusted, so **recommendation: use `comparator` with `--paranoid` for any result that the owner will publish or rely on.** Whether `comparator` ships with the pinned toolchain: **UNVERIFIED**.

Record each check result: goal hash, candidate hash, exit status, messages, axiom list, `lean-toolchain` value, Mathlib commit, image digest, time, and verdict (PROVED, NOT PROVED, TIMEOUT, ERROR).

The model can also write a wrong statement that Lean still proves. Lean checks the proof, not the meaning. A human must read the statement.

## 7. Data, memory, and audit record

### 7.1 Choice D: proof-state storage

| Option | Pros | Cons |
|---|---|---|
| D1. Use `MemoryPort` rows (long-term mode). | No new store. Per-profile isolation exists. | Rows are generic bytes. Session mode is not saved. Weak fit for a lemma graph. |
| D2. Module-owned store in the container work folder (files plus SQLite), behind `ProofStorePort`. | Fits proof trees and attempts. Stays with the module. | One more store to back up. |
| D3. Files only, one folder per run. | Simple. Easy to export and hash. | Slow search across runs. |

**Recommendation: D2**, and write short summaries to `MemoryPort` in long-term mode if the owner wants memory across runs.

### 7.2 Auditable record
- `ProofLogPort` writes an append-only log: one entry per model request, model answer, check, and verdict.
- Each entry holds the SHA-384 hash of its content and the hash of the entry before it. This hash chain shows later edits.
- Store full prompts and answers as files named by hash. The core `AuditPort` gets one short row per step, because `AuditRow` holds no content.
- Optional later: sign the log head with hybrid Ed25519 + ML-DSA-65 (ADR-0015). TBD.
- Do not log hosted keys. ADR-0023 keeps only key names.

## 8. Evaluation

### 8.1 Choice E: benchmark

| Option | Pros | Cons |
|---|---|---|
| E1. miniF2F. Formal olympiad and school problems; Lean split has 244 test and 244 valid problems (https://github.com/openai/miniF2F, README). | Shared benchmark. Fixed valid/test split. | Not research-level. Public, so contamination is likely. |
| E2. Held-out Mathlib lemmas, hidden from prompts. | Closer to library work. We control the split. | Hard to keep hidden from hosted models. Needs a pinned Mathlib. |
| E3. A set of large machine proofs to shorten and explain. | Matches target use 1. | No standard set found. Readability is hard to score. |

**Recommendation: E1 for a baseline, plus E2 for library-style work. Add E3 when a set exists.**

Metrics (PROPOSED):
- pass@k: share of goals PROVED within k attempts, by the section 6 rule.
- Budget per solve: model calls, tokens, wall time, and cost.
- Checker time per attempt.
- For readability: Lean line count, and a human score by the owner. No standard readability metric was verified.

Contamination: public benchmarks can be in model training data. Report the benchmark version and date. Keep E2 statements out of prompts used for tuning. Treat hosted-model scores as possibly contaminated.

## 9. Model source

### 9.1 Choice F

| Option | Pros | Cons |
|---|---|---|
| F1. Local models only (`LocalModelPort`). | Works offline. No data leaves the machine. No hosted cost. | Local proof ability is not measured here. UNVERIFIED. |
| F2. Hosted models only (`HostedModelPort`). | Access to frontier models. | Needs network and keys. Blocked for offline-only profiles. Cost. |
| F3. Both, chosen per profile. | Flexible. Local fallback when hosted is refused. | More paths to test. |

**Recommendation: F3.** Use the existing ports. A hosted call runs `ready_hosted_call`: offline gate first, then the TLS gate (`app/meldi-core/src/hosted.rs:100-106`). If the provider lacks `X25519MLKEM768`, the call fails. There is no classical fallback. Bedrock stays later (ADR-0023).

## 10. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Resource exhaustion by model-written Lean code. | CPU, RAM, time, and disk limits. Kill and record. |
| Model claims a proof without a check. | Only the checker sets PROVED. The UI shows the check record. |
| `sorry`, custom axioms, or `native_decide` smuggled in. | Axiom check. Reject `sorryAx`, `Lean.trustCompiler`, and unlisted axioms. |
| Proved statement differs from the asked statement. | Compare statements. Use `comparator` against a trusted challenge. |
| Malicious proof attacks the checker. | Container fence, no network, `comparator --paranoid`. |
| Mathlib drift. | Pin toolchain and Mathlib commit. Record them. |
| Cost of hosted loops. | Budgets, stop rules, cost per solve in evaluation. |
| Prompt injection inside imported Lean files or papers. | Treat file text as data. The module gives the model no shell and no network. |
| Container tier or JSON-RPC host slips. | Keep the ports stable. Use fake adapters and the `testkit` feature for contract tests. |
| PQ gap at Mathlib download. | Build-time fetch only, PQ check, local mirror or manual copy if the host lacks `X25519MLKEM768`. |
| Audit log edited. | Append-only log with hash chain. |

## 11. Testkit

Add contract tests behind the `testkit` feature with fake adapters: a fake checker that returns fixed results, and a fake model. Tests must show: a `sorry` proof is not PROVED; a timeout is not PROVED; a hosted call without `X25519MLKEM768` is refused; an offline-only profile makes no hosted call.

## 12. Open decisions for Zachary

Accepted by Zachary Springer, Dec 28, 2026 6:35 PM ET (Dev Tech Lead chat). All 9 choices are accepted.

1. Where does the math module run? **Accepted: A2**: container tier, JSON-RPC 2.0 stdio.
2. How does the module talk to Lean? **Accepted: C1**: CLI batch first; REPL later.
3. Which model source? **Accepted: F3**: local and hosted, per profile, with the PQ and offline gates.
4. Where is proof state stored? **Accepted: D2**: module-owned store behind `ProofStorePort`.
5. Which benchmark? **Accepted: E1 + E2**: miniF2F plus held-out Mathlib lemmas.
6. How are versions pinned? **Accepted: B1**: pin `lean-toolchain` and the Mathlib commit in the image.
7. Is `comparator --paranoid` required for PROVED, or only for published results? **Accepted: required for published or relied-on results.**
8. Which resource limits and loop budgets? **Accepted: set after a measurement spike.** TBD.
9. May the build fetch Mathlib from the public cache, or only from a local mirror? **Accepted: local mirror unless the public host is shown to offer `X25519MLKEM768`.**

## 13. Not verified

- The Nature article content (HTTP 503).
- The "~100k lines" claim. Science says 300,000 lines.
- Mathlib cache size, image size, and Lean check times.
- Resource limit values and loop budgets.
- Whether the Mathlib cache host, the Lean download host, or hosted model providers offer `X25519MLKEM768`.
- Whether `comparator` ships with a given pinned toolchain.
- Ability of local models on proof tasks.
- The container tier and JSON-RPC stdio host status in the Meldilorn Project. `main` shows no runtime spawn and no open pull requests.
- `DecisionModelPort` and `ModelPort` as code traits. They are in docs only.

## 14. Amendment: proof verdict stays off (2026-12-29)

Zachary decided on Dec 29, 2026, 7:40 AM ET: option C now, option A in the next PR.

The R3 gates failed on proof trust. A custom harness that shares a process with untrusted Lean code cannot be made safe by a denylist.

| Option | Pros | Cons |
|---|---|---|
| A. Comparator kernel replay for every verdict. | Independent kernels check the proof. Matches the Lean manual advice for malicious proofs. | Needs a real Lean pin and `comparator` on the host. This wave has neither. |
| B. Keep the custom harness and add more filters. | Small code change. | Untrusted code still shares the checker process. Initialize IO, name shadowing, and denylist gaps remain. Filtering does not make that safe. |
| C. Every verdict is NOT PROVED until a later PR adds comparator with real Lean. | Fail closed. No runtime flag can turn PROVED on. | The module cannot mark a proof as proved in this PR. |

**Pick: C now. A next.** A code change is the only way to return PROVED. There is no env var, config, or request field that turns PROVED back on.

The custom harness may stay as a diagnostic. It is known unsound: initialize IO, name shadowing, and denylist gaps. It cannot reach the verdict. Comparator replaces it.

Architecture lesson: untrusted code that shares a process with its checker cannot be made safe by filtering.
