# Phase 3 build plan

- Status: Draft. This plan orders the product build. The phase 3 table below records each answer with a label. The label list is in that table. The ADRs hold the architecture picks. This plan does not add a pick that is not in that table.
- Date: 2026-12-05. Decisions recorded 2026-12-05.
- Owner: Dev Architect. Reviewers: Dev Design, Dev Security.
- Sources: `../prd/prd-v0.1.md`, `../specs/` (empty except `.keep`), `../open-questions.md`, `../follow-ups.md`, ADR-0001 to ADR-0011, and the design set in this folder.
- Language: ASD-STE100. Short sentences. Active voice.
- `../specs/` has no living spec yet. The first feature slice writes a change folder. See `../README.md` section 4.

A line marked PROPOSED is not a decision. This plan does not pick it. An owner decides. A new decision needs an ADR. Label the ADR answer. Use "Own words" for typed text only. Use "Selected option (team pick)" or "Selected option (not the team pick)" for a card.

The scaffold in `app/` is slice P3-0. It has no product feature. The kernel crates are not in this slice. ADR-0013 allows those crates in a later slice. This plan does not add them.

## PR #2 security carries

The gate files stay off the repo. The design docs say that. This plan uses the text that the docs and the PR #2 thread record.

### C-1 through C-8

The PR #2 thread labels one security item `C-8`. That item is Dev Security `SHOULD-ML2-9`. The rule is: turning sharing off ends the other profile's live read of the shared scope at once. "Keep" covers only copies already written before turn-off. New writes are not shared. The PRD records that rule as the 2026-11-29 update on R-MEM-5. Slice P3-8 closes the code for that rule.

The repo, the PR #2 GitHub review list, and the PR #2 thread do not contain items labeled C-1, C-2, C-3, C-4, C-5, C-6, or C-7. This plan does not invent those labels. Later pulls reused the label C-1 for other reviews. Those reviews are not this gate.

The first PR #2 security pass also named three spike conditions. They are not C-labels.

- SHOULD-ML2-1: pin the ONNX Runtime binary before `ort-backend` runs outside the spike. Source: `../changes/spike-s1-laya-rust/design.md`. The product binary does not enable that backend.
- SHOULD-ML2-2: check the full Laya revision and the weight hash before load. The spike crate does that check. The product does not ship Laya.
- SHOULD-ML2-3: run `cargo audit` and `cargo deny check` on that spike head. That pass was a check of one head. It is not a P1 sharing-gate item.

Spike S1 is INCONCLUSIVE. The Python comparison did not run. A product Laya slice does not start from that result.

### R-ML2 code-gate items

`data-and-memory.md` section 8 and `security-and-sandboxing.md` section 8 record the same lines. The owner of the open point is Dev Security.

| ID | What the code must do | Slice that closes it |
|---|---|---|
| R-ML2-11 | A kept row carries the receiving profile's owner id. Turn-off and Keep write an audit row. Phase 3 Q7 says the core makes a random 128-bit owner id at first run and checks it on every read path. | P3-8 |
| R-ML2-15 | Keep leaves out rows the owner deleted during Pending. The held state stays owner-only. | P3-8 |
| R-ML2-16 | A dialog close or Esc is No answer. Only an explicit Cancel control restores sharing. | P3-8 |
| R-ML2-17 | A read that is running at the turn-off instant ends or is refused. Each read checks the share state. The state change is atomic. There is one terminal answer. | P3-8 |
| R-ML2-19 | Delete names what it purges. Delete does not remove source rows. A test asserts that the source rows are unchanged. | P3-8 |
| R-ML2-20 | A non-owner path cannot see the snapshot. The paths are queries, export, diff, search, embedding indexes, and backups. The store marks the snapshot and fails closed. | P3-8 |
| R-ML2-21 | A purge or discard removes the bytes from the live store and every index. The record states what stays in SQLite free pages, the WAL, and backups. The code does not claim a secure erase. | P3-8 |
| R-ML2-22 | The confirm text escapes the profile name. The UI renders that name as text. | P3-8 |
| R-ML2-23 | The audit row holds state, ids, and time. The row has no snapshot content. | P3-8 |
| R-ML2-24 | An edit during Pending does not change the snapshot. On Keep, a redacting edit still hands over the old text. The UI says this. A test covers it. | P3-8 |
| R-ML2-25 | If the no-answer audit row is missing, the next open writes it once for that pending id. | P3-8 |

R-ML2-13 was the PROPOSED Keep sentence. Phase 3 Q9 (Zachary, 2026-12-05) replaces the test strings with four labels. Test 8 asserts "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". There is no second confirm. The outcomes stay the same. The old sentence is not the test string.

Phase 3 Q8 set the scope-name limit at 128 UTF-8 bytes after NFC, and it left the allow-list OPEN. ADR-0021 supersedes that line.

Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision. It covers aws-lc-rs 1.19.0 behind `TrustVerifier`, the v1 envelope, and the ASCII scope-name rule. The name matches `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. P3-8 checks that rule. P3-7 records it and does not implement it.

### Tests 1 to 15

The list in `data-and-memory.md` section 6 is the P1 sharing gate. ADR-0011 is ACCEPTED. Phase 3 Q10 accepts the agent design list. P3-8 implements the sharing gate, including R-ML2-11 and the Q9 labels. P3-9 implements the accepted agent-design tests. It is not blocked.

| Test | Exit | Slice |
|---|---|---|
| 1 | Cancel restores the live read and discards the snapshot. Cancel after a restart does the same. | P3-8. This test also closes C-8 for the live read. |
| 2 | No answer keeps the snapshot across a restart. The system does not choose Delete. A missing no-answer audit row is written once (R-ML2-25). | P3-8 |
| 3 | Keep hands over the turn-off snapshot, except rows the owner deleted. A later source write is absent from the copy (C-8, R-ML2-15, R-ML2-24). | P3-8 |
| 4 | A delete during Pending removes that row from the snapshot and its indexes. | P3-8 for that delete. The "source profile deleted" audit name is accepted (phase 3 Q10). P3-9 covers that part. |
| 5 | Delete of the share purges the snapshot. Source rows stay. The receiver has no kept copy and no derived cache, index, or embedding (R-ML2-19, R-ML2-21). | P3-8 |
| 6 | A profile that is not the owner cannot read the snapshot. | P3-8 for that read. Source view, export of the snapshot, and a receiver write ban are accepted (phase 3 Q10). P3-9 covers those parts. |
| 7 | Each state change writes one audit row. The fields are owner id, time, state name, pending id, source profile id, receiving profile id, and scope name. The row has no snapshot content (R-ML2-23). The scope name is escaped. The old max of 128 UTF-8 bytes after NFC (phase 3 Q8) is superseded by ADR-0021. | P3-8 |
| 8 | The test asserts the phase 3 Q9 labels: "Give a copy", "End with no copy", "Turn sharing back on", and "Decide later". The profile name renders as text (R-ML2-22). There is no second confirm. | P3-8 |
| 9 | A second turn-off on the same scope does not take a second snapshot. | P3-9. Phase 3 Q10 accepts the rule. |
| 10 | A scope change or an opt-in change during Pending does not change the snapshot. A new receiver does not join that pending choice. | P3-9. Phase 3 Q10 accepts the rule. |
| 11 | One owner choice covers every receiver. Deleting one receiver leaves the snapshot when another receiver remains. | P3-9. Phase 3 Q10 accepts the rule. |
| 12 | Esc and a dialog close leave the choice pending (R-ML2-16). | P3-8 |
| 13 | A read in flight ends or is refused. A Keep and Cancel race ends in one terminal state and one audit row (R-ML2-17). | P3-8 |
| 14 | One test covers export, diff, search, embedding indexes, and a backup listing (R-ML2-20). | P3-8 |
| 15 | The receiver can export the kept copy. A later source delete does not remove that copy. A write made during Pending is visible after Cancel. | P3-8 |

## Build slices

The order follows the PRD. Spikes S1 and S2 are recorded. Spike S3 is still a spike, and the PRD places it before the MVP. P0 slices come before P1 product features. A blocked slice stays in the list. Work on it starts after the owner decision.

### P3-0. App shell scaffold

- Scope: a Tauri 2 shell and a Leptos CSR page in `app/`. One window. One command, `app_version`. `withGlobalTauri` is true. The page calls `window.__TAURI__.core.invoke`. That global is the public API (https://v2.tauri.app/reference/config/#withglobaltauri). The capability allows that command only. No shell, fs, or http plugin. The packaged window loads local files. `devUrl` is `http://127.0.0.1:1420`. A packet capture of process start is untested. The CSP text and the page-load resource list are tested.
- Phase 3 Q5 is a selected option (not the team pick). The card text is "always run the core as a localhost service" (ADR-0014). The desktop UI, the browser UI, the self-host path, `UiPort`, loopback, and the auth note are team detail.
- Listen gate: the first core-listen slice is the first slice that opens a socket. That slice cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation. P3-0 does not add a listener. P3-12 uses the same gate.
- Stack: Tauri documents a Leptos setup (https://v2.tauri.app/start/frontend/leptos/). Leptos CSR is https://leptos.dev/. The shell is Tauri 2 (https://v2.tauri.app/). The IPC connect source `ipc: http://ipc.localhost` is the example in the Tauri CSP doc (https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/security/csp.mdx). Published page: https://v2.tauri.app/security/csp/.
- Exit test: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, and `cargo test --locked --workspace` pass for the root workspace and for `app/`. The wasm32 build of `meldi-ui` exits 0. Run `app/ci/build-frontend.sh` before `window_shows_the_command_version`. That test names the script when `app/dist` is missing. It reads the window text and the page-load resource URLs. `unlisted_command_is_refused` calls a command that is not on the allow list. `csp_allows_only_local_assets` reads the CSP. `app/ci/run-gitleaks.sh` prints the gitleaks version and a leak count of 0 for `origin/main..HEAD`. A unit test reads the product source and fails if it contains `__TAURI_INTERNALS__`.
- Carries closed: the product-code follow-up for `__TAURI_INTERNALS__`. The product-code follow-up for the gitleaks version in the scan log.
- Carries still open: diff-view virtualization. C-8. Every R-ML2 row. Tests 1 to 15.

### P3-1. Spike S3 sandbox sketch

- Scope: the PRD section 7 spike. A `SandboxPort` trait sketch. One WASM module (Wasmtime) and one container module (Podman and Docker) use the same manifest fixture. The core checks the permission list before it calls the adapter. The spike writes the first escape tests. It does not ship an adapter. ADR-0008 is ACCEPTED. ADR-0015 picks the signature algorithms. This slice does not implement them. The spike result is `../changes/spike-s3-sandbox/result.md`.
- Exit test: a grant that fails the core check does not call the adapter (the R-SAFE-7 row in `security-and-sandboxing.md`). The result file records each tested field. It does not say both adapters enforce every manifest field. Wasmtime CLI `--dir` accepted a write of a write:false path. Podman and Docker returned EROFS for that write.
- Carries closed: none of the sharing gate.

### P3-1a. Granted-path hold

- Scope: `app/meldi-core`. The core checks one read grant before `SandboxPort`. Approval is on that grant. The container plan mounts the owner-approved host file, read-only, with the S3 isolation flags (`--network=none`, `--user 65534:65534`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit=32`, `--memory=128m`). `host_path` must equal that approved file. A directory form is refused. The Wasmtime CLI hold is `NotReadOnly`. The core returns that error and does not call the port. Wasmtime stays the PRD default tier. This slice does not run it. Path checks in this slice are lexical. P3-1b canonicalizes the host file. This slice does not spawn a runtime, does not open a socket, and does not implement crypto.
- Exit test: the rows in `../changes/granted-path-hold/specs/sandbox-port/spec.md`. This slice meets R-SAFE-7. It partly meets R-SAFE-6 because only the container tier runs.
- Carries closed: none of the sharing gate.

### P3-1b. Open one granted host file

- Scope: `app/meldi-core`. The core stores the read approval. `apply_read` takes a grant id. The core canonicalizes the approved host file and opens that regular file read-only. Then it calls `SandboxPort` for a read-only hold. A symlink that leaves the grant, a canonical path outside the granted file, a missing file, and a directory leave the port uncalled. A hold that is not read-only still leaves the port uncalled. The directory check reads the file type. A trailing slash is not the only check. Wasmtime stays the PRD default tier. This slice does not run it. This slice does not spawn a runtime, does not open a socket, and does not implement crypto.
- Seccomp: Spike S3 copies `/usr/share/containers/seccomp.json` and denies socket calls. That deny is the loopback block in the spike. This tree has no copy of that host base profile. This slice does not add `seccomp=` to the argv. It does not claim a loopback block. `--network=none` stays.
- Exit test: the rows in `../changes/open-granted-file/specs/sandbox-port/spec.md`. The granted-path rows still apply. This slice meets R-SAFE-7. It partly meets R-SAFE-6 because only the container tier runs.
- Carries closed: PR2R3-2 (file-type check). PR2R3-3 (the docs match the code). P3-4 / PR2R3-1 is the crate-private record: `record_read` is `pub(crate)`, so only this crate stores an Allow record.
- Open follow-ups: P3-1 / PR3-3 stays open until P3-14 proves the mount. P3-3 / PR3-1 is the parent-directory race (`openat2` / `RESOLVE_BENEATH`). P3R2-2 / PR3R2-2: there is no owner-only approval path. The owner-prompt slice needs its own gate. `apply_write` still takes `Approval` (PR3-5). Seccomp and the loopback block (PR2-4). A live container run. `O_NONBLOCK` stays set on the returned fd.
- Carries closed in P3-1c: `CoreError::Adapter` does not store the adapter string. `FileRule`, `Manifest`, `PathHoldPlan`, and `OpenedGrant` do not implement `Debug`.

### P3-1c. Container binding fails closed

- Scope: `app/meldi-core`. Container binding fails closed on every platform, including an explicit macOS path. The core returns `NoHandoff`. It emits no mount. `/proc/self/fd/N` and `/dev/fd/N` name an fd in this process. The Docker daemon resolves its own fd table. A macOS VM cannot see `/dev/fd`. The standard library opens with `O_CLOEXEC`, so a spawned Podman does not inherit the fd. No handoff exists. This slice does not build one. Runtime argv stays in the adapter, and that function also returns `NoHandoff`. This slice does not spawn Podman or Docker. It does not claim a live container run. It does not add an endpoint, a listener, or crypto. Seccomp, the loopback block, `openat2` / `RESOLVE_BENEATH`, the owner-only approval path, and `apply_write` stay carries.
- Exit test: the rows in `../changes/container-checked-fd/specs/sandbox-port/spec.md`. The requirement to cite is line 109 of that file. This slice meets R-SAFE-7. It does not meet the container half of R-SAFE-6 until P3-14 proves the mount. P3-1 / PR3-3 stays open until that slice proves the mount.
- Carries closed: none of P3-1 / PR3-3.
- Carries still open: P3-1 stays open until P3-14 proves the mount. ADR-0019 accepts Option A with Option D. The options note is `checked-fd-handoff-options.md`. That note is DECIDED. P3-14 is the build slice. This plan does not build it here. P3-3 / PR3-1 (`openat2` / `RESOLVE_BENEATH`). P3R2-2 / PR3R2-2 (no owner-only approval path). `apply_write` still takes `Approval` (PR3-5). Seccomp and the loopback block (PR2-4). A live container run. `O_NONBLOCK` stays set.

### Proposed spike. Harness comparison

- Status: PROPOSED. This plan does not build the spike. Zachary decides before any code. The doc is `harness-comparison-spike.md`.
- The spike uses one local model on a 16 GB CPU-only machine. It does not build a handoff. It does not close P3-1 / PR3-3.

### P3-2. Profile store

- Scope: save, diff, rollback, and copy (R-PROF-1, R-PROF-2, R-PROF-3, R-PROF-4, R-PROF-8). The core has no industry-specific logic.
- Encoding: ADR-0012 accepts strict JSON. The codec sits behind a port. This slice is not blocked on the encoding question. The plain-language word list (phase 3 Q22) is still not written. The slice does not invent the words. The save conflict labels are phase 3 Q23.
- Exit test: the rows in `profile-model.md` section 6 for those requirement IDs.
- Copy takes no version. The Copy row in `../changes/profile-store/specs/profile-store/spec.md` does not return `UnknownVersion`.
- Keep theirs does not yet reject a profile whose `profile_id` differs from its directory. This plan does not add that code. The memory-modes slice adds the test and the code.
- Carries closed: none of the sharing gate.

### P3-3. Memory modes

- Scope: none, session, and long-term memory (R-MEM-1, R-MEM-3, R-AUTH-2, R-OFF-1). Each row has an owner id. A query without a profile id fails.
- Store: ADR-0012 accepts SQLite (https://www.sqlite.org/). One file per profile. This slice is not blocked on the backend question. A fake in-memory adapter can back kernel tests. It is not the product default. Phase 3 Q7 sets the owner id check. Phase 3 Q24: session notes are not saved.
- Exit test: the R-MEM-1, R-MEM-3, R-AUTH-2, and R-OFF-1 rows in `data-and-memory.md` section 6.
- Carries closed: none of tests 1 to 15. Those tests are P1.

### P3-4. Safety rules

- Scope: allow, ask, and deny. The audit log. Secrets by name only. The core still checks the permission list (R-SAFE-1, R-SAFE-2, R-SAFE-3, R-SAFE-4, R-SAFE-5, R-SAFE-14, R-TOOL-3).
- The signer is not in this slice. ADR-0015 stays ACCEPTED. Zachary confirmed the pair. He did not name it first. The envelope design was OPEN and blocked signing code. That sentence is superseded by ADR-0021. Owner: Dev Security. Phase 3 Q18 field grammars are OPEN. Owner: Dev Security. This slice does not invent them.
- Exit test: the matching rows in `security-and-sandboxing.md` section 6. R-SAFE-10 and R-SAFE-13 stay TODO in that table until their text exists. The granted-path slice and the open-file slice meet R-SAFE-7 and partly meet R-SAFE-6.
- Carries closed: none of the sharing gate.

### P3-5. Local model clients

- Scope: Ollama and llama.cpp (R-MDL-1). Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp. A profile that uses only local models starts with no network (R-OFF-1, R-NFR-1). The listen address stays localhost (R-NFR-2).
- The selected option in ADR-0017 is "Record roles only, pick model after test". Team detail, Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. This slice does not name a weight file and does not set a size. Named models in that ADR are Team detail.
- Exit test: a fake local server answers one request with the network to other hosts blocked. A missing fallback follows R-MDL-6.
- Carries closed: none of the sharing gate.

### P3-6. Simple mode UI

- Scope: forms and templates through `UiPort` (R-UI-1, R-UI-3, R-UI-4). The page stays in the Tauri shell from P3-0. Labels are plain. Each setting has one sentence of help.
- Exit test: the R-UI-1, R-UI-3, and R-UI-4 rows in `ui-ux-spec.md` section 6.
- Carries closed: none of the sharing gate. Virtualization stays open until P3-10.

### P3-7. Built-in trust verifier

- Scope: `TrustVerifier` before a plug-in load. The built-in verifier. Offline checks. Revoke. A verifier switch asks the owner (R-SAFE-15 through R-SAFE-21, R-SAFE-9).
- ADR-0015 stays ACCEPTED. The selected option (card t916s4947, 3:16 PM CT) is "Hybrid Ed25519 + ML-DSA-65, both required". The earlier line that left the envelope OPEN is superseded by ADR-0021. Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision. It covers aws-lc-rs 1.19.0 behind `TrustVerifier`, the v1 envelope, and the ASCII scope-name rule. Phase 3 Q12 is a selected option (team pick): revoke at once.
- Exit test: the matching rows in `security-and-sandboxing.md` section 6, after the ADR.
- Carries closed: none of the sharing gate.

### P3-8. P1 sharing gate

- Scope: the accepted turn-off path in ADR-0011 and the PRD R-MEM-5 updates. Hidden snapshot. The outcomes are Keep, Delete, Cancel, and no answer. The labels are the phase 3 Q9 strings. The R-ML2 rows in the table above, including R-ML2-11. Tests 1, 2, 3, 5, 7, 8, 12, 13, 14, and 15. The delete and read parts of tests 4 and 6. Test 8 asserts the Q9 labels.
- The owner id is a random 128-bit owner id (phase 3 Q7). Zachary approved Option A on 2026-12-11 at 11:21 CT. The approval is an owner chat decision. The name is ASCII. The pattern is `^[a-z0-9]+([-_][a-z0-9]+)*$`. The length is 1 to 128 raw bytes. P3-8 checks that rule. P3-7 does not.
- Exit test: the tests named in this slice pass with the network blocked (R-OFF-1). C-8 passes when a new source write after turn-off is absent from the kept copy and the live read has ended.
- Carries closed when the slice passes: C-8. R-ML2-11, R-ML2-15, R-ML2-16, R-ML2-17, R-ML2-19, R-ML2-20, R-ML2-21, R-ML2-22, R-ML2-23, R-ML2-24, R-ML2-25. Tests 1, 2, 3, 5, 7, 8, 12, 13, 14, and 15. The delete and read parts of tests 4 and 6.
- Carries still open until P3-9: tests 9, 10, and 11. The source-deleted part of test 4. The view, export, and receiver-write parts of test 6. Those rules are a selected option (team pick). The old allow-list and bidi list for test 7 are superseded by ADR-0021. Owner: Dev Security.

### P3-9. Proposed sharing rules

- Scope: the agent design list in ADR-0011. Phase 3 Q10 accepts it. Tests 9, 10, and 11. The source-profile-deleted part of test 4. The view, export, and receiver-write parts of test 6.
- The decision is not blocked. This slice starts that code in the core gate.
- Exit test: the matching tests in the list above pass.
- Carries closed: whichever of tests 9, 10, and 11 the owner accepts.

### P3-10. Workflow graph and diff

- Scope: the advanced UI (R-UI-2, R-WF-1, R-WF-2, R-WF-4). The diff view renders only the visible rows. That work closes the open virtualization follow-up. This slice implements the graph and the visible window.
- Exit test: a diff fixture larger than the S2b row count renders the visible rows. The S2b medians stay in ADR-0010. This slice records its own measurement. It does not reuse those medians as a product target.
- Carries closed: the diff-view virtualization follow-up.

### P3-10a. Agent loop run

- Scope: one profile run starts one agent loop. A declared tool pauses for the owner. `read_note` and `list_notes` run after approval. Tool output is data. The change folder is `../changes/agent-loop-run/`.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/agent-loop-run/specs/agent-loop-run/spec.md`.

### P3-10b. Starter templates on the page

- Scope: the simple page lists the three starter templates. The owner saves one as a profile. The change folder is `../changes/starter-templates/`. Resume opens the audit file before it takes the held pause.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/starter-templates/specs/starter-templates/spec.md`.

### P3-10c. Profile export and import on the page

- Scope: the page exports and imports one profile. The change folder is `../changes/profile-export-page/`. A profile load error on resume keeps the held pause.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/profile-export-page/specs/profile-export-page/spec.md`.

### P3-10d. Module pins on the page

- Scope: the page pins one module file. The lockfile stores the id, the version, and the SHA-384 digest. Export and import keep those pins. The change folder is `../changes/module-pins/`. Save uses the bundle id check. A refused import writes one Deny row.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/module-pins/specs/module-pins/spec.md`.

### P3-10e. Profile versions on the page

- Scope: the page copies a profile, lists versions, shows the plain diff, and rolls back. The change folder is `../changes/profile-versions-page/`. A foreign lock has its own page text. A pin round trip checks the SHA-384 digest.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/profile-versions-page/specs/profile-versions-page/spec.md`.

### P3-10f. Save conflict choices on the page

- Scope: when an outside edit stops a save, the page offers "Keep mine", "Keep theirs", and "Save as copy". The change folder is `../changes/save-conflict-page/`. The shell IPC test calls diff and rollback. Rollback restores the pins of the earlier version.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/save-conflict-page/specs/save-conflict-page/spec.md`.

### P3-10g. Memory mode on the page

- Scope: the page saves none, session, or long-term for the open profile. The change folder is `../changes/memory-mode-page/`. A set save choice with no outside edit is refused. Save as copy keeps the source pins. A failed Keep mine or Keep theirs maps the lock error.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/memory-mode-page/specs/memory-mode-page/spec.md`.

### P3-10h. Memory sharing on the page

- Scope: the page shares one memory scope after an extra confirm step. The owner can turn sharing off. The turn-off labels are the phase 3 Q9 strings. The change folder is `../changes/memory-share-page/`. A legacy id can still read and save a memory mode. Copy and import leave no stored mode. Rollback does not change the mode.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/memory-share-page/specs/memory-share-page/spec.md`.

### P3-10i. View, export, and delete stored memory

- Scope: the page views, exports, and deletes stored notes for the open profile. The change folder is `../changes/memory-notes-page/`. A profile cannot share with itself. End with no copy ends a pending share.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/memory-notes-page/specs/memory-notes-page/spec.md`.

### P3-10j. Offline only and readiness on the page

- Scope: the page saves `offline_only` and shows which modules need the network before a run. A run or a resume refuses a non-loopback call and a tool that is not a note tool while the flag is true. `check_network_grant` is a hook for a later module network grant. A loopback local model still runs. A rollback keeps offline only on when the current flag is true and the old flag is false or missing. The change folder is `../changes/offline-only-page/`.
- This slice does not add MCP. Phase 3 Q13 stays.
- Exit test: the rows in `../changes/offline-only-page/specs/offline-only-page/spec.md`.

### P3-11. Other P1 product work


- Scope, after the slices above: MCP tools (R-TOOL-2, https://modelcontextprotocol.io/), module pinning (R-PROF-6), export and import (R-PROF-5), starter templates (R-PROF-7), the product sandbox adapters (R-SAFE-6, R-SAFE-7, R-SAFE-8), and the localhost browser UI (R-UI-5). This slice implements pinning, export and import, and the starter templates. It does not add MCP or stdio protocol code. Phase 3 Q13 says this phase does not add protocol code. The sandbox adapters and the localhost browser UI stay out. ADR-0016 picks JSON-RPC 2.0 over stdio for modules that are not MCP tools. The MCP requirement stays in the PRD.
- Exit test: the matching rows in the design docs. Escape tests pass before an adapter is called shipped (ADR-0008).
- Carries closed: none of the sharing gate beyond what P3-8 and P3-9 already close.

### P3-12. Self-host command

- Scope: R-NFR-4. Phase 3 Q20: the required command starts the core binary on loopback. No container runtime. An optional Compose file may come later. It binds `127.0.0.1` only. The earlier PROPOSED command was Docker Compose. That is not the required command.
- ADR-0014 records the private bind (phase 3 Q21). The build of that bind is later. The decision is not blocked. The default bind stays loopback.
- Exit test: the documented command binds the core to loopback. If this slice adds a listener, the slice cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation. That is the same gate as the first core-listen slice (ADR-0014). The private bind is not part of this exit test.
- Listener status: `meldi-local` now listens on `127.0.0.1` with PQ TLS 1.3 and no exception. The change folder is `../changes/p3-12-listener/`. The listener cites Dev Security gate GATE-meldilorn-pr25-8597fa2-DS.md, sha256 6ac60196fd1480f85d375bf0f4847450c55c69b7a59962982e11a340f25308e2, PASS WITH SHOULDS, 2026-12-14. The file is not public.
- Carries closed: none of the sharing gate.

### P3-13. Open-source launch

- Scope: the PRD P2 list. Contributor docs, the module test kit (R-MOD-5), the license files, a Dev Security pass, and Zachary's explicit OK.
- Checklist additions (Zachary, 2026-12-05):
  - Phase 3 Q1 is a selected option. On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. Reserve `meldi` and `meldilorn` when the repo goes public. Do not reserve them before that. The crates.io policy forbids a package that exists only to reserve a name (https://crates.io/policies). This plan reads the launch step as publishing the real crates. An empty placeholder would still conflict with that policy.
  - Phase 3 Q2: team knockout search only. Search USPTO and the web for "Meldilorn" and "meldi" in software. No lawyer clearance.
- This slice is not blocked on whether to reserve the names. This plan does not publish crates. The license legal-review line in `../README.md` is a different topic from Q2. It stays.
- Exit test: the P2 list in PRD section 7 is checked off only after those gates.
- Carries closed: none of the sharing gate.

### P3-14. Private staging copy

This section is its own later slice. It is not part of the profile store. It is not part of memory modes.

- Status: ACCEPTED by ADR-0019. This slice builds the private copy and the staged mount plan.
- Scope: a private staging directory with owner-only permissions. The core copies bytes from the checked source fd. The staged file has its own protection. The slice sets a size limit and fails closed above that limit. Drop deletes the staged file on a normal return and on unwind. SIGTERM, SIGKILL, abort, and `process::exit` leave the file until the next startup sweep. A source edit after the copy is not in the staged file. Any failed check emits no mount (Option D).
- ADR-0019 accepts Option A with Option D. Zachary approved the long-term recommendation; that recommendation is A + D (Dec 10, 2026, 2:24 PM CT). Option C stays deferred. It may return as a Linux-only add-on outside `meldi-core`. `meldi-core` keeps `forbid(unsafe_code)`.
- This slice adds no crypto. It adds no endpoint. It adds no listener.
- Exit test: a staged file that passes every check has a read-only mount plan. A failed check has no plan. A later source edit is not in the staged file.
- P3-1 / PR3-3 stays open until a live container run mounts the staged file. P3-14 proves the staged copy and the mount plan. It does not prove a live container mount.
- Carries closed: none of the live container mount.

## Phase 3 answers (2026-12-05)

Zachary answered most questions by selecting a card option. He did not type most of these sentences. The same labels are in `../open-questions.md`.

- **Selected option (team pick):** he selected the team's recommended card option.
- **Selected option (not the team pick):** he selected another card option, or he typed his own card answer.
- **Own words:** a typed chat message only. The quote is exact.
- **Team detail:** extra text from the team. It is not his card answer and it is not a typed chat message.

November Q1 to Q23 in `../open-questions.md` are a different closed list. Do not mix the two lists.

The reserve-names question was November Q24 in `../open-questions.md` and phase 3 Q1 here. That clash is closed. Reserve-names is phase 3 Q1 only. Phase 3 Q24 is session notes only.

Rows Q2, Q3, Q4, Q6, Q8, Q10, Q12, Q13, Q14, Q16, Q17, Q18, Q19, Q20, Q22, Q25, Q26, Q27, and Q28 are selected options (team pick). Q11 and Q15 are selected options (not the team pick). Q1: team-pick status not recorded in this repo. This table does not invent a card id for those rows.

| # | Label | Answer | Record |
|---|---|---|---|
| Q1 | Selected option | On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. | P3-13 |
| Q2 | Selected option (team pick) | Knockout search only (USPTO and the web) for "Meldilorn" and "meldi" in software. No lawyer clearance. | P3-13 |
| Q3 | Selected option (team pick) | Strict JSON. Codec behind a port. | ADR-0012. Unblocks P3-2. |
| Q4 | Selected option (team pick) | Grow `app/` into the one product workspace. One lock. `meldi-core` first. No Tauri dependency in kernel crates. Spikes stay apart. This is not November Q4. | ADR-0013. The ADR does not add the crate. P3-1a adds `meldi-core`. |
| Q5 | Selected option (not the team pick) | "always run the core as a localhost service" | ADR-0014 |
| Q5 | Team detail | Desktop, browser, and self-host use `UiPort`. Loopback bind. Socket auth. The Tauri "no http plugin" note. The CSP note. The listen gate. | ADR-0014. P3-0 does not listen. |
| Q6 | Selected option (team pick) | SQLite default `MemoryPort`. One file per profile. | ADR-0012. Unblocks P3-3. |
| Q7 | Selected option (team pick) | A random 128-bit owner id. The core makes it at first run. It stores it, compares it at start, and checks it with the profile id on every read path. Fail closed. Import rewrites it. | Unblocks the R-ML2-11 question for P3-8. |
| Q8 | Selected option (team pick) | Max 128 UTF-8 bytes after NFC. Reject a longer name. Do not truncate. Superseded by ADR-0021 for the scope-name rule. | ADR-0021 |
| Q8 | Team detail, superseded by ADR-0021 | The allow-list and the bidi list were OPEN. ADR-0021 records the ASCII scope-name rule. | ADR-0021 |
| Q9 | Selected option (team pick) | Labels "Give a copy", "End with no copy", "Turn sharing back on", "Decide later". No second confirm. | Test 8. |
| Q10 | Selected option (team pick) | Accept the ADR-0011 agent design list. | Unblocks P3-9. |
| Q11 | Own words | 2026-12-05, 1:20:14 PM CT: "Pick the X25519MLKEM768 hybrid post quantum algorithm for signing". `X25519MLKEM768` is a key exchange. It cannot sign. | Not a signature algorithm. |
| Q11 | Selected option (not the team pick) | Card t916s4947, "Confirm two Meldilorn records". Shown at 1:58:13 PM CT on 2026-12-05. Answered at 3:16 PM CT. "Hybrid Ed25519 + ML-DSA-65, both required". The team pick was Ed25519 minisign only. | ADR-0015. Stays ACCEPTED. |
| Q11 | Team detail | Key-set, encrypted backup, key ids, and crate vet. `X25519MLKEM768` is a key exchange. It cannot sign. The team applies it to TLS only. | ADR-0015 |
| Q11 | Team detail, superseded by ADR-0021 | The envelope design was OPEN. ADR-0021 records the v1 binary envelope. | ADR-0021 |
| Q12 | Selected option (team pick) | Revoke at once. One audit row. | Security design. |
| Q13 | Selected option (team pick) | MCP for tools. JSON-RPC 2.0 over stdio for other types. No protocol code in phase 3. | ADR-0016. P3-11 does not add that code. |
| Q14 | Selected option (team pick) | `schemars` 1.x at build and test time on a local machine. Committed schemas. Drift test. Pinned version. | ADR-0016. Fit is [UNVERIFIED]. |
| Q15 | Own words | 2026-12-05, 1:23:59 PM CT: "For the local model we want a Laya type classifier/orchestrator, as well as a light weight open source llm" | ADR-0017 |
| Q15 | Selected option (not the team pick) | "Record roles only, pick model after test". | ADR-0017 |
| Q15 | Team detail | Dev Tech Lead wording, not the card answer: a Laya-type classifier and orchestrator, and a lightweight open-source LLM. Choose that LLM after the 16 GB CPU-only test. Qwen3-4B, Qwen2.5-1.5B, Qwen3-8B, Q4_K_M, and Apache-2.0. He did not choose these names. | ADR-0017 section "Team detail" |
| Q16 | Selected option (team pick) | Retrieval is in the first release. | No requirement id. P0 versus P1 is not said. |
| Q17 | Selected option (team pick) | `nomic-embed-text-v1.5` candidate. `bge-small` fallback. Store the model id. | ADR-0017. Hub id for the fallback is not named. |
| Q18 | Selected option (team pick) | Manifest amendments. A manifest is a request, not a grant. | Security design. |
| Q18 | Team detail, OPEN | The field grammars. Owner: Dev Security. | Not written. |
| Q19 | Selected option (team pick) | Run `cargo-cyclonedx`, `cargo audit`, and `cargo deny` on a local machine. Syft later if images ship. GitHub Actions is not a gate. | Security design. |
| Q20 | Selected option (team pick) | Self-host command is the core binary on loopback. | P3-12. The exit test includes the listen gate. |
| Q21 | Selected option (not the team pick) | "write an ADR now for one owner-set private address" | ADR-0014 |
| Q21 | Team detail | Refuse `0.0.0.0`, `::`, and empty. Auth is required. TLS is 1.3 only. `X25519MLKEM768` (IANA `0x11EC`) is required on endpoints we control. Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. `X25519MLKEM768` is a key exchange. It cannot sign (RFC 10024). These TLS sentences are Team detail. No vendor overlay. IP literal only. No hostname. No DNS lookup. Normalize `::ffff:a.b.c.d` to IPv4 before the range check. Allow loopback, RFC 1918, 169.254.0.0/16, `fc00::/7`, and `fe80::/10` with a scope id. Refuse 100.64.0.0/10, multicast, unspecified, and every public address. A port-forward can expose a private address. Dev Security covers that in the auth design. | ADR-0014. Build later. |
| Q22 | Selected option (team pick) | Closed versioned plain-language dictionary. "Show the text change" in advanced mode. | Word list is not written. |
| Q23 | Selected option (team pick) | Keep mine / Keep theirs / Save as copy. No auto-merge. Batch 1 card answer. Dev Tech Lead logged it at 1:11 PM CT on 2026-12-05. Same log note as Q24. | Profile model. Not the November shell question. |
| Q24 | Selected option (team pick) | "session notes are not saved". Batch 1 card answer. Dev Tech Lead logged it at 1:11 PM CT on 2026-12-05. | Data and memory. |
| Q25 | Selected option (team pick) | Updates are optional and manual. No startup check. No Tauri updater. | Deployment. |
| Q26 | Selected option (team pick) | Replay is test-only with fake models. | Product replay waits for an ADR. |
| Q27 | Selected option (team pick) | S1b is next. Do not start it in this change. | Separate PR later. |
| Q28 | Selected option (team pick) | Windows third-party modules are Wasm only. | No OS-level claim until a Windows test passes. |

November Q1 through Q23 in `../open-questions.md` are resolved. ADR-0010 closed November Q23. `ui-ux-spec.md` and `deployment.md` now say that. Phase 3 Q23 is the save conflict.

## What this phase does not do

- It does not publish crates (phase 3 Q1). Names are reserved at public launch, not in this phase.
- It does not add a startup network call, a license check, or telemetry (R-OFF-1, R-OFF-2). A packet capture of process start is untested. `csp_allows_only_local_assets` and `window_shows_the_command_version` cover the CSP and the page-load URLs.
- It does not put secrets in files. Profiles will store names only (R-SAFE-5).
- It does not build a product feature inside P3-0.
- It does not virtualize the diff view inside P3-0.
