# Open Questions for Zachary

- Owner: Dev Architect. Status: Live. Add a date when a question closes.
- Two lists share digits. The November 2026 table below is closed. Its Q1 to Q23 are not phase 3 Q1 to Q23. Phase 3 Q1 to Q28 are the live numbers. The same numbers are in `design/phase3-build-plan.md`.
- The reserve-names question was Q24 in this file. That number collided with phase 3 Q24 (session notes). The reserve-names question is phase 3 Q1 only. This file no longer uses Q24 for it.

| # | Question | Why it matters | Blocks |
|---|---|---|---|
| ~~Q1~~ | ~~MVP persona.~~ **RESOLVED 2026-11-29 8:47 AM CT:** MVP serves Zachary only. Product scope is every industry; CAD and film are examples among many; new "domain profile" concept (PRD 4.1-4.3). | — | — |
| ~~Q2~~ | ~~Desktop app?~~ **RESOLVED 2026-11-29 8:47 AM CT:** Yes: desktop app (Tauri wrapper around the Rust UI) plus browser UI on localhost (ADR-0007, PRD R-UI-5). | — | — |
| ~~Q3~~ | ~~Offline?~~ **RESOLVED 2026-11-29 8:47 AM CT:** Offline is REQUIRED. Local models + local modules run with no network; hosted-API modules degrade clearly (PRD R-OFF-1 to R-OFF-6, all P0 except 5-6 P1). | — | — |
| ~~Q4~~ | ~~Who publishes modules?~~ **RESOLVED 2026-11-29 9:32 AM CT:** only Zachary and local folders publish modules now; a public registry comes at the open-source launch. | — | — |
| ~~Q5~~ | ~~Memory sharing?~~ **RESOLVED 2026-11-29 8:47 AM CT:** Memory per profile; opt-in sharing (PRD R-MEM-3 to R-MEM-5). | — | — |
| ~~Q6~~ | ~~First domains?~~ **RESOLVED 2026-11-29 9:32 AM CT:** first domain profiles = software development, research, CAD and simulation. | — | — |
| ~~Q7~~ | ~~Accounts?~~ **RESOLVED 2026-11-29 8:51 AM CT:** single owner for now; no accounts or roles in the MVP; keep an owner ID in data for later multi-user (PRD R-AUTH-1, R-AUTH-2). | — | — |
| ~~Q8~~ | ~~Hardware floor?~~ **RESOLVED 2026-11-29 9:32 AM CT:** CPU-only, 16 GB RAM; GPU optional. | — | — |
| ~~Q9~~ | ~~License?~~ **RESOLVED 2026-11-29 8:51 AM CT:** dual Apache 2.0 or MIT (SPDX `Apache-2.0 OR MIT`), the common Rust convention. Not legal advice; legal review before public launch. | — | — |
| ~~Q10~~ | ~~Project name?~~ **RESOLVED 2026-11-29 9:56 AM CT:** Meldilorn; short name Meldi. PROPOSED CLI `meldi`, crate prefix `meldi-`; free on crates.io (quick check). **A real trademark search and legal advice are still required before public use.** | — | — |
| ~~Q11~~ | ~~Docs site?~~ **RESOLVED 2026-11-29 9:56 AM CT (changed from 9:32 AM private GitHub Pages):** local only for now; PROPOSED preview `mdbook serve` on localhost. Paid GitHub Pages plan removed; hosting can be revisited. | — | — |
| ~~Q12~~ | ~~Pick for each of ADR-0001 to ADR-0005.~~ **RESOLVED 2026-11-29 8:27 AM CT:** hybrid; file + lockfile; Rust core; graph + agent-loop steps; permission list + container. | — | — |
| ~~Q13~~ | ~~ADR-0006 pick.~~ **RESOLVED 2026-11-29 8:38 AM CT:** microkernel outside, hexagonal inside. | — | — |
| ~~Q14~~ | ~~UI stack.~~ **RESOLVED 2026-11-29 8:38 AM CT:** Rust UI (ADR-0007). **RESOLVED 2026-12-04 (date only):** Leptos CSR in a Tauri shell (ADR-0010). The question card was sent on 2026-12-04 at 10:56 AM CT (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CT (17:32:51 UTC); the exact answer time is not recorded. The merge commit is archived history, not public. | — | — |
| ~~Q15~~ | ~~Laya path.~~ **RESOLVED 2026-11-29 8:38 AM CT:** spike S1 in Rust (candle), then ONNX (ort); Python sidecar in its own container as fallback. | — | — |
| ~~Q16~~ | ~~Rust version?~~ **RESOLVED 2026-11-29 9:32 AM CT:** stable Rust only; pinned MSRV; raise it deliberately (by a change folder). | — | — |
| ~~Q17~~ | ~~Container runtime as a required dependency?~~ **RESOLVED 2026-11-29 8:42 AM CT (ADR-0008):** No. WASM is the default and needs no install; a container runtime (Podman or Docker) is needed only for modules that need native code, GPU, or Python. | — | — |
| ~~Q18~~ | ~~ADR-0008 pick.~~ **RESOLVED 2026-11-29 8:42 AM CT:** tiered, swappable sandbox plug-in; per-profile override; custom adapters at the highest trust tier; core always enforces the permission list. | — | — |
| ~~Q19~~ | ~~Spike time boxes?~~ **RESOLVED 2026-11-29 9:32 AM CT:** short time boxes; each spike writes a result either way (pass or fail). | — | — |
| ~~Q20~~ | ~~macOS OS-level sandbox?~~ **RESOLVED 2026-11-29 9:32 AM CT:** skip macOS `sandbox-exec`; on Mac, modules use WASM or containers. | — | — |
| ~~Q21~~ | ~~Weaker-than-minimum sandbox override?~~ **RESOLVED 2026-11-29 8:47 AM CT:** ALLOWED WITH WARNING (changed from the proposed "no"). Warning names exactly the extra access; confirm; logged; per module; revocable (ADR-0008 rule 3; PRD R-SAFE-11 to R-SAFE-14). | — | — |
| ~~Q22~~ | ~~Top-tier trust signing?~~ **RESOLVED 2026-11-29 8:51 AM CT:** ADR-0009 `TrustPort` with swappable verifiers; start = project key OR owner local key in OS keychain; logged; revocable; Sigstore and two-key later. | — | — |

| ~~Q23~~ | ~~If the framework pick is Dioxus: Dioxus desktop target or Tauri wrapper?~~ **RESOLVED 2026-12-04 (date only):** Option A, Leptos CSR in a Tauri shell (ADR-0010). The question card was sent on 2026-12-04 at 10:56 AM CT (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CT (17:32:51 UTC); the exact answer time is not recorded. Dioxus desktop was not built. | — | — |
| — | Reserve-names left this table. It is phase 3 Q1. Selected option. On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. Reserve `meldi` and `meldilorn` when the repo goes public, not before. | — | — |

---

## Explanations for open questions (plain words; Zachary decides)

### Q7. One owner, or multi-user accounts? (clarification) — RESOLVED: single owner (option A), design room for B
**What the question means.** An "account" is a named login inside the harness. The question is: does the harness only ever have one person (the owner), or can several people each log in with their own profiles, memory, and permissions?

| Option | Plain summary | Pros | Cons |
|---|---|---|---|
| A. Single owner | One person. No login screen on the desktop app; a local password or OS login protects it. | Simplest. Nothing to manage. Fits the MVP (Zachary only). | A family or team on one server must share everything or run separate copies. |
| B. Owner + local users | The owner can add other local users on the same install. Each user has their own profiles and memory. The owner sets limits. | Fits a home server or a small team. Still offline. | Login, roles, and per-user isolation must be built and security-tested. |
| C. External identity (SSO, OIDC) | Users log in with an outside identity provider. | Fits companies. | Needs network for login (conflicts with offline unless cached); much more work; not needed for the MVP. |

**Team note [OUR ANALYSIS]:** Design for A now, but keep a `user_id` in the data model so B can come later without a rewrite. C is out of scope for now. This is not a decision; Zachary picks.

### Q9. Open-source license (explanation) — RESOLVED: Apache 2.0 / MIT dual
Sources: Choose a License overview, https://choosealicense.com/licenses/ ; Apache 2.0 text, https://www.apache.org/licenses/LICENSE-2.0 ; MIT, https://opensource.org/license/mit ; MPL 2.0 FAQ, https://www.mozilla.org/en-US/MPL/2.0/FAQ/ ; AGPL 3.0, https://www.gnu.org/licenses/agpl-3.0.html [page returned 403 to our fetch; UNVERIFIED in this pass]; Rust API guidelines recommend "MIT OR Apache-2.0" dual licensing for Rust crates, https://rust-lang.github.io/api-guidelines/necessities.html

| Option | Plain summary | Pros | Cons |
|---|---|---|---|
| MIT | Do anything; keep the copyright notice. | Shortest; most familiar. | No explicit patent grant. Others can close-source forks. |
| Apache 2.0 | Like MIT, plus an explicit patent grant and patent-retaliation clause, and a NOTICE file. | Patent protection for users and contributors. Common in AI infra (goose, Letta, Wasmtime, Firecracker; see ADR-0008 sources). | Longer text. Closed forks still allowed. |
| AGPL 3.0 | Copyleft: anyone who runs a modified version as a network service must share their source. | Stops closed SaaS forks. | Many companies avoid AGPL; fewer contributors and adopters. Plug-in authors may worry about license reach [UNVERIFIED legal detail]. |
| MPL 2.0 | File-level copyleft: changes to MPL files must be shared; new files can use other licenses. | Middle ground: protects core files, allows proprietary plug-ins. | Less familiar; mixed-license repos need care. |
| Apache 2.0 + MIT dual ("MIT OR Apache-2.0") | Users pick either license. The Rust ecosystem norm. | Maximum compatibility in Rust (crates can be reused anywhere). | Two license files; patent grant applies only if the user picks Apache. |

**Recommendation (team):** Apache 2.0 for the project. Reason: permissive (more contributors), explicit patent grant, common in AI and Rust infrastructure. Dual "MIT OR Apache-2.0" for small reusable crates is a reasonable variant. This is not legal advice. Zachary decides.

### Q22. How does a custom sandbox adapter get the highest trust tier? (explanation) — RESOLVED: ADR-0009 (option 2 as first verifier behind TrustPort)
Background: ADR-0008 says sandbox adapters must be in the highest trust tier, because an adapter builds the fence for other modules. The question is who can put an adapter in that tier.

| Option | Plain summary | Pros | Cons |
|---|---|---|---|
| 1. Project key only | Only adapters signed with the project's release key load. | Strongest central control. | Power users cannot run their own adapter (for example a home-made Firecracker adapter) without the project signing it. |
| 2. Project key or local owner key | Adapters load if signed by the project key **or** by a key that the owner made on this machine. | Power users can write and run their own adapters. Still needs a deliberate signing step. | If the owner's key is stolen, an attacker can sign an adapter. |
| 3. Per-install allowlist | The owner lists the exact adapter hashes allowed on this install. No keys. | Simple; exact. | Every update needs a new hash; easy to forget; weak audit trail. |
| 4. Sigstore keyless | Sign with a short-lived certificate tied to an identity (for example a GitHub account) and record it in a public transparency log. Sources: https://www.sigstore.dev/ ; https://docs.sigstore.dev/cosign/signing/overview/ | No long-lived keys to lose. Public, auditable record. | Needs network to sign and, by default, to verify [UNVERIFIED: offline verification options not checked]. Conflicts with offline-first unless verification can be cached. |
| 5. Two-key | An adapter needs two signatures (for example project key + owner key). | Hardest to abuse. | Most friction; blocks home-made adapters unless the project signs them. |
| 6. Confirm-only | No signing; the owner just confirms a warning at install. | Easiest. | Weak: a warning is not a control; malware can trick a user. |

**Recommendation (team):** Option 2. The owner's local key lives in the OS keychain (for example via the Rust `keyring` crate, 4.2.0: https://github.com/open-source-cooperative/keyring-rs [UNVERIFIED: fit not tested]). Every adapter install and every signature check is logged, and the owner can revoke a key or an adapter at any time. Add Sigstore (option 4) later for public, project-published adapters, with cached verification so offline use still works. Zachary decides.

## Phase 3 questions (same numbers as the build plan)

The label list is in `design/phase3-build-plan.md`. Use that list. Do not use the old "Own words" definition. **Selected option (team pick)** means he selected the team's recommended card option. **Selected option (not the team pick)** means he selected another card option, or he typed his own card answer. **Own words** means a typed chat message only. The quote is exact. **Team detail** is extra team text.

| # | Decision | Record |
|---|---|---|
| Q1 | Selected option. On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. | P3-13 checklist. crates.io policy forbids a name-only package (https://crates.io/policies). |
| Q2 | Selected option (team pick). Team knockout search (USPTO and the web) for "Meldilorn" and "meldi" in software. No lawyer clearance. | P3-13 checklist. Supersedes the November Q10 legal-advice sentence for this search. |
| Q3 | Selected option (team pick). Profile files are strict JSON. The codec sits behind a port. | ADR-0012 |
| Q4 | Selected option (team pick). Grow `app/` into the one product workspace. One lock. `meldi-core` first. Kernel crates take no Tauri dependency. Spikes stay apart. This is not November Q4 (who publishes modules). | ADR-0013 |
| Q5 | Selected option (not the team pick): "always run the core as a localhost service". Team detail: `UiPort`, loopback, socket auth, the Tauri plugin note, and the CSP note. Listen gate: the slice that adds a listener cites a Dev Security gate file (path and sha256). The slice review checks it. | ADR-0014 |
| Q6 | Selected option (team pick). SQLite is the default `MemoryPort`. One file per profile. | ADR-0012 |
| Q7 | Selected option (team pick). A random 128-bit owner id. The core makes it at first run. Store it in store metadata and config. Compare it at start. Check it with the profile id on every read path, including search, embeddings, export, and backup listing. Fail closed. Import rewrites it. | `design/data-and-memory.md` |
| Q8 | Selected option (team pick): max 128 UTF-8 bytes after NFC. Reject a longer name. Do not truncate. OPEN team detail: the allow-list and the bidi list. Owner: Dev Security. | `design/data-and-memory.md` |
| Q9 | Selected option (team pick). Dialog labels: "Give a copy", "End with no copy", "Turn sharing back on", "Decide later" (Esc or close). Outcomes stay the same. No second confirm. | Test 8 |
| Q10 | Selected option (team pick). Accept the ADR-0011 agent design list. That list covers tests 9, 10, and 11, and the former PROPOSED parts of tests 4 and 6. | ADR-0011 |
| Q11 | Own words, 2026-12-05, 1:20:14 PM CT: "Pick the X25519MLKEM768 hybrid post quantum algorithm for signing". `X25519MLKEM768` is a key exchange. It cannot sign. The team applies it to TLS only. That use is team detail. Selected option (not the team pick), card t916s4947, "Confirm two Meldilorn records", shown at 1:58:13 PM CT on 2026-12-05 and answered at 3:16 PM CT: "Hybrid Ed25519 + ML-DSA-65, both required". The team pick was Ed25519 minisign only. Team detail: key-set, encrypted backup, key ids, crate vet, and TLS `X25519MLKEM768`. OPEN: the envelope design. Owner: Dev Security. It blocks any signing code. | ADR-0015 stays ACCEPTED. Does not replace the ADR-0009 signer rule. |
| Q12 | Selected option (team pick). Revoke at once. Deny new calls. Cancel running calls. Stop the module. One audit row. | `design/security-and-sandboxing.md`. Closes the ADR-0009 "next load" detail. |
| Q13 | Selected option (team pick). MCP for tools. JSON-RPC 2.0 over stdio for other module types. No protocol code in phase 3. | ADR-0016 |
| Q14 | Selected option (team pick). `schemars` 1.x at local build and test time. Commit the schema files. Drift test. Pin the version. | ADR-0016 |
| Q15 | Own words (2026-12-05, 1:23:59 PM CT): "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm". Selected option (not the team pick): "Record roles only, pick model after test". Team detail, Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. Qwen3-4B, Qwen2.5-1.5B, Qwen3-8B, Q4_K_M, and Apache-2.0. He did not choose these names. | ADR-0017 |
| Q16 | Selected option (team pick). Knowledge-base retrieval is in the first release. | No PRD requirement id. "First release" does not say P0 or P1. |
| Q17 | Selected option (team pick). Embedding default candidate `nomic-embed-text-v1.5`. Fallback name `bge-small`. Network-off bake-off on the owner's docs. Store the model id with the vectors. | ADR-0017. The Hub id for `bge-small` is not named. |
| Q18 | Selected option (team pick): manifest amendments. The manifest is a request, not a grant. OPEN team detail: the field grammars. Owner: Dev Security. | `design/security-and-sandboxing.md` |
| Q19 | Selected option (team pick). Run `cargo-cyclonedx`, `cargo audit`, and `cargo deny` on a local machine. Syft later if images ship. GitHub Actions is not a gate. Zachary does not pay for Actions. | `design/security-and-sandboxing.md` |
| Q20 | Selected option (team pick). The required self-host command starts the core binary on loopback. No container runtime. Optional Compose file later. Bind `127.0.0.1` only. | `design/deployment.md`. Replaces the PROPOSED Docker Compose command. The P3-12 exit test includes the listen gate. |
| Q21 | Selected option (not the team pick): "write an ADR now for one owner-set private address". Team detail: refuse `0.0.0.0`, `::`, and empty. Auth is required. TLS is 1.3 only. `X25519MLKEM768` (IANA `0x11EC`) is required on endpoints we control. Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. `X25519MLKEM768` is a key exchange. It cannot sign (RFC 10024). These TLS sentences are Team detail. No vendor overlay. IP literal only. No hostname. No DNS lookup. See ADR-0014 for the range list. | ADR-0014 |
| Q22 | Selected option (team pick). The plain-language diff dictionary is closed and versioned. Advanced mode has "Show the text change". | `design/profile-model.md`. The word list is not in the decision. |
| Q23 | Selected option (team pick). Keep mine / Keep theirs / Save as copy. No auto-merge. Batch 1 card answer. Dev Tech Lead logged it at 1:11 PM CT on 2026-12-05. Same log note as Q24. | `design/profile-model.md`. Not the November Q23 shell question. |
| Q24 | Selected option (team pick): "session notes are not saved". Batch 1 card answer. Dev Tech Lead logged it at 1:11 PM CT on 2026-12-05. | `design/data-and-memory.md` |
| Q25 | Selected option (team pick). Updates are optional and manual. No startup check. No Tauri updater. | `design/deployment.md` |
| Q26 | Selected option (team pick). Replay is test-only and uses fake models. Product record and replay wait for an ADR. | `design/agent-runtime-and-models.md` |
| Q27 | Selected option (team pick). Next spike is S1b. Compare `laya` 0.5.7 in Python with the Rust Candle output. Same pinned revision and weights as S1. Write the question set and the tolerance before the run. Use a container. Turn the network off after one fetch. No product sidecar. | Not started in the decision PR. |
| Q28 | Selected option (team pick). On Windows, third-party modules are Wasm only. No OS-level sandbox claim until a Windows test passes. | `design/security-and-sandboxing.md` |
