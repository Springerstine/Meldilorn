# Spike S2b results

- Status: measured. ADR-0010 accepts Option A (Leptos CSR in a Tauri shell).
- Date: 2026-12-04 (date only).
- Code: `../../../spikes/s2b/`.
- Script: `../../../spikes/s2b/measure-shell.sh`.
- Log: [measure-shell.log](../../../spikes/s2b/logs/measure-shell.log). The log is in this tree. It records `EXIT:0`. The old head id is archived history, not public.
- Compiler: `rustc 1.100.1`. `CARGO_BUILD_JOBS=2`.
- Decision: Option A (Leptos CSR in a Tauri shell). ADR-0010 is ACCEPTED. The question card was sent on 2026-12-04 at 10:56 AM CT (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CT (17:32:51 UTC); the exact answer time is not recorded. The card text is in that ADR. The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit".

Targets below are PROPOSED. This spike records measurements.

## Round 6 rerun

Round 6 rerun: failed (Tauri build EXIT:101, gdk-3.0 missing; wasm-opt EXIT:127, not installed). Not a measurement. Its logs are in `spikes/s2b/logs/r6-failed-rerun/`. The old run id is archived history, not public.

## How the shell run works

The same Tauri release shell loads option A, then option C, three times. The order is A, C, A, C, A, C ([tauri-shell-summary.txt](../../../spikes/s2b/logs/tauri-shell-summary.txt)).

- Option A: Leptos client-side render.
- Option C: Dioxus web/wasm in that same shell.
- Option B: Dioxus desktop. This spike did not build it. `spikes/s2b/dioxus-app/src/main.rs` line 16 is a `compile_error!`.

Each load drops its first loop. Each load then records 10 runs. A run times one pan step and one diff switch. `performance.now()` wraps the update and `getBoundingClientRect`. Paint is not timed. Every load in the summary reports `timer_resolution_ms=1.000`. That is the smallest positive step the page observed.

After each recorded step the page checks that the `#camera` transform changed and that 2000 diff rows exist. The summary script exits if a run fails that check. The shell log ends with `EXIT:0`.

That passing log does not store the camera transform from before the pan. `spikes/s2b/leptos-app/src/measure.rs` and `spikes/s2b/dioxus-app/src/measure.rs` are Rust source. They do not run as Rust in the measured pages. The measured pages run as WebAssembly in the Tauri webview. `measure-shell.sh` runs on the host. The wasm that produced the passing log does not send `camera_before`. The current source and the summary script require that string and exit if it is empty. This round did not re-run the timings. The table below comes from the passing log in this tree. The old head id is archived history, not public.

The window log shows all six URLs ([tauri-shell-run.out](../../../spikes/s2b/logs/tauri-shell-run.out)). The measure log prints `page_load_proved=A,C,A,C,A,C`.

## Tauri shell results

Source: [tauri-shell-summary.txt](../../../spikes/s2b/logs/tauri-shell-summary.txt). Raw lines: [tauri-shell-samples.jsonl](../../../spikes/s2b/logs/tauri-shell-samples.jsonl).

These medians and p90 values pool the 30 recorded runs of each option. The first loop of each load is not in the pool.

| Measure | A. Leptos in Tauri | C. Dioxus web in Tauri |
|---|---|---|
| Pan, one step, ms | count 30, min 6.000, median 6.000, p90 7.000, max 8.000 | count 30, min 7.000, median 7.000, p90 7.000, max 8.000 |
| Diff render (pre-aligned rows, no diff algorithm), ms | count 30, min 132.000, median 136.500, p90 148.000, max 160.000 | count 30, min 120.000, median 124.500, p90 129.000, max 138.000 |

The release ELF is `11408472` bytes ([tauri-release-bytes.txt](../../../spikes/s2b/logs/tauri-release-bytes.txt)).

Tauri process VmHWM at 3 seconds is `176124` kB ([tauri-vmhwm-3s.status](../../../spikes/s2b/logs/tauri-vmhwm-3s.status)). Chrome memory is a different process. Do not compare the two high-water marks.

## Page weight

The shell size logs add the wasm-bindgen wasm file and the glue js file. They do not add Dioxus snippet js.

| Option | wasm bytes | glue js bytes | wasm + glue js |
|---|---|---|---|
| A. Leptos | 714519 | 35918 | 750437 |
| C. Dioxus web | 861436 | 59201 | 920637 |

Logs: [leptos-sizes.txt](../../../spikes/s2b/logs/leptos-sizes.txt), [dioxus-web-sizes.txt](../../../spikes/s2b/logs/dioxus-web-sizes.txt).

`spikes/s2b/count-page-weight.sh` stats the same dist folders. Its log is [page-weight-snippets.txt](../../../spikes/s2b/logs/page-weight-snippets.txt). The wasm bytes match the table. Leptos has no snippet js, so the weight stays 750437. Dioxus snippet js is 24434 bytes across 5 files. The Dioxus weight with those files is 945071. Option A is 170200 bytes lighter on the glue files (920637 minus 750437) and 194634 bytes lighter with the snippets (945071 minus 750437).

Leptos `wasm-opt` exited 0 and wrote `237725` bytes ([leptos-wasm-opt.out](../../../spikes/s2b/logs/leptos-wasm-opt.out), [leptos-sizes.txt](../../../spikes/s2b/logs/leptos-sizes.txt)). The page does not load that file. Dioxus `wasm-opt` exited 1. The log quotes:

```
[parse exception: invalid code after misc prefix: 17 (at 0:465314)]
Fatal: error parsing wasm
```

Source: [dioxus-web-wasm-opt.out](../../../spikes/s2b/logs/dioxus-web-wasm-opt.out). The size log says `wasm_opt_bytes=missing`. A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified.

## Headless Chrome

These numbers are not the Tauri shell timings. Accessibility and first render were measured only in headless Chrome. The first-render value is one sample. Treat it as noise. `measure.mjs` starts Chrome with `--no-sandbox` for these local pages only. The pan column is a `requestAnimationFrame` interval, so it sits on the frame cap.

| Measure | Leptos page | Dioxus web page |
|---|---|---|
| First render, ms (one sample, noise) | 21.4 | 18.3 |
| Pan frame interval, ms | count 30, min 16.6, median 16.7, max 16.7 | count 30, min 16.5, median 16.7, max 16.8 |
| Diff render (pre-aligned rows, no diff algorithm), ms | 116.7 | 83.4 |
| Chrome VmHWM, KiB | 481716 | 497016 |
| JS heap used, bytes | 3386901 | 2021121 |
| axe-core violations | 0 on the graph and 0 on the diff | 0 on the graph and 0 on the diff |

Logs: [browser-leptos.json](../../../spikes/s2b/logs/browser-leptos.json), [browser-leptos.out](../../../spikes/s2b/logs/browser-leptos.out) (`EXIT:0`), [browser-dioxus-web.json](../../../spikes/s2b/logs/browser-dioxus-web.json), [browser-dioxus-web.out](../../../spikes/s2b/logs/browser-dioxus-web.out) (`EXIT:0`). Both JSON files are in this tree. The old head id is archived history, not public.

This is not a WCAG 2.2 AA claim (https://www.w3.org/TR/WCAG22/). A screen reader was not run.

## Root workspace after the move

Spike S2b is not a member of the root workspace. [root-workspace.log](../../../spikes/s2b/logs/root-workspace.log) is in this tree. The old head id is archived history, not public.

- `grep -n spike-s2b Cargo.lock` wrote no matching lines and exited 1 ([root-lock-s2b-grep.txt](../../../spikes/s2b/logs/root-lock-s2b-grep.txt)).
- `cargo build --workspace` exited 0 ([root-build.out](../../../spikes/s2b/logs/root-build.out)).
- `cargo test --workspace` exited 0 ([root-test.out](../../../spikes/s2b/logs/root-test.out)).
- `cargo clippy --workspace --all-targets -- -D warnings` exited 0 ([root-clippy.out](../../../spikes/s2b/logs/root-clippy.out)).

## Logs

The copies of `measure-shell.log` and `supply-check.log` had absolute paths replaced in archived history, not public. Those two files are not raw. This round does not edit a log after the run, except a redaction of history ids on the head line and a loss of the tool path on six gitleaks command lines. No measured value changed. The six command lines that lost the tool path are `spikes/s2b/logs/gitleaks-from-archived-history.txt` line 3, `spikes/s2b/logs/gitleaks-from-archived-history-r6.txt` line 3, `spikes/s2b/logs/gitleaks-from-archived-history-r7.txt` line 3, `spikes/s2b/logs/gitleaks-round4.txt` line 3, `spikes/s2b/logs/head-check.log` line 18, and `spikes/s2b/logs/supply-check.log` line 18. Three gitleaks logs were renamed. Their old names held a history id. The new names are `gitleaks-from-archived-history.txt`, `gitleaks-from-archived-history-r6.txt`, and `gitleaks-from-archived-history-r7.txt`. The head line is no longer raw in these S2b files:

- `spikes/s2b/logs/measure-shell.log`
- `spikes/s2b/logs/measure-shell-aborted-before-commit.log`
- `spikes/s2b/logs/measure-shell-page-load-grep.log`
- `spikes/s2b/logs/root-workspace.log`
- `spikes/s2b/logs/browser-leptos.json`
- `spikes/s2b/logs/browser-dioxus-web.json`
- `spikes/s2b/logs/measure-builds-clean.txt`
- `spikes/s2b/logs/measure-builds-r6.stdout`
- `spikes/s2b/logs/page-weight-snippets.txt`
- `spikes/s2b/logs/sha-mismatch-parent-mktemp.log`
- `spikes/s2b/logs/supply-check.log`
- `spikes/s2b/logs/head-check.log`
- `spikes/s2b/logs/gitleaks-round4.txt`
- `spikes/s2b/logs/gitleaks-from-archived-history.txt`
- `spikes/s2b/logs/gitleaks-from-archived-history-r6.txt`
- `spikes/s2b/logs/gitleaks-from-archived-history-r7.txt`
- `spikes/s2b/logs/r6-failed-rerun/measure-shell.log`
- `spikes/s2b/logs/r6-failed-rerun/browser-leptos.json`
- `spikes/s2b/logs/r6-failed-rerun/browser-dioxus-web.json`

Six logs outside S2b also lost a history id. No measured value changed. They are `spikes/s1b-laya-parity/logs/parity.json` line 3, `spikes/s1b-laya-parity/logs/python.json` line 3, `spikes/s1b-laya-parity/logs/rust.json` line 3, `spikes/s1b-laya-parity/logs/run.txt` line 1, `spikes/s1b-laya-parity/logs/stamp.txt` line 1, and `spikes/s3-sandbox/logs/tier-results.json` line 3.

One shell run started before the script was committed. Its log is [measure-shell-aborted-before-commit.log](../../../spikes/s2b/logs/measure-shell-aborted-before-commit.log). A later run loaded every page and wrote samples, then exited 1 because the first page URL had no `load=1`. That log is [measure-shell-page-load-grep.log](../../../spikes/s2b/logs/measure-shell-page-load-grep.log). The numbers in the table above come from the passing log only.

## Not measured

- A screen reader.
- Paint time. The timer stops at forced layout.
- GPU frame time. The Tauri log reports `libEGL warning: DRI3 error`.
- Dioxus desktop.
- A cold build in this round. The release commands in `measure-shell.log` reused the existing target directories.

## Pan jump

An earlier summary recorded pan medians of 0.000 ms and 2.000 ms. That summary is archived history, not public. The summary file in this tree, [tauri-shell-summary.txt](../../../spikes/s2b/logs/tauri-shell-summary.txt), records 6.000 ms and 7.000 ms. A likely cause is that the later script shows the diff and then mounts the graph again before the next pan, so the forced layout includes that remount. The earlier script panned a graph that stayed mounted. The 6.000 ms and 7.000 ms medians differ by one 1.000 ms timer tick. Treat the pan step as a tie.

## Recommendation

ADR-0010 accepts Option A (Leptos CSR in a Tauri shell). The question card was sent on 2026-12-04 at 10:56 AM CT (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CT (17:32:51 UTC); the exact answer time is not recorded.

The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit". Dev Tech Lead's best-fit pick on that delegation is Option A. That sentence is the Tech Lead's pick. It is not the question-card pick.

Option A pros: Tauri documents a Leptos setup (https://v2.tauri.app/start/frontend/leptos/). The page is 170200 bytes lighter on the glue files, and 194634 bytes lighter with Dioxus snippet js. `wasm-opt` exited 0. The pan step ties option C within one 1.000 ms tick (6.000 versus 7.000).

Option A cons: diff render is 12.000 ms slower (136.500 versus 124.500). 12.000 / 124.500 is 0.096, about 9%.

Why not C: `wasm-opt` exited 1 with `invalid code after misc prefix: 17` ([dioxus-web-wasm-opt.out](../../../spikes/s2b/logs/dioxus-web-wasm-opt.out)). A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified. The bundle is larger. The diff lead is too small to matter. Both medians exceed 120 ms for 2000 rows.

Why not B: `compile_error!` at `dioxus-app/src/main.rs:16` gates the desktop build because of the `glib` 0.18.5 advisory. The desktop renderer was not built.

Lesson: when the measured options are near a tie, pick the one with fewer open problems and the better-documented path. Fix the shared bottleneck by design.

Follow-up: the diff view needs row virtualization. Render only the visible rows. Both options exceed 120 ms. This spike does not implement it. The product build should not call `__TAURI_INTERNALS__`. That name is an internal API. This note does not change the spike. See `../../follow-ups.md`.

## Option A: Leptos CSR in Tauri

Pros: Tauri documents a Leptos setup. The page weight is 750437 bytes. `wasm-opt` exited 0. The pan median of 6.000 ms is one timer tick from option C.

Cons: The diff-render median was 136.500 ms, 12.000 ms slower than option C. Headless first render is one noisy sample.

Architecture lesson: when the measured options are near a tie, pick the path with fewer open problems. The shared diff cost needs virtualization, not a framework change.

## Option B: Dioxus desktop

Pros: none measured in this spike.

Cons: The desktop feature does not compile. The spike stops it with `compile_error!` at `dioxus-app/src/main.rs:16`. The root `Cargo.lock` still contains `glib` 0.18.5 from spike S2 ([dioxus-desktop-glib-tree.out](../../../spikes/s2b/logs/dioxus-desktop-glib-tree.out)). That crate version is not what stops the s2b build. The s2b lock's `glib` crate is 0.22.11 because the desktop feature is not a dependency.

Architecture lesson: a security gate belongs in the build, as a compile error, so a later run cannot treat the blocked target as measured.

## Option C: Dioxus web in Tauri

Pros: The same shell loaded this page between the Leptos loads. The diff-render median was 124.500 ms.

Cons: `wasm-opt` exited 1 with `invalid code after misc prefix: 17`. A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified. The page weight is 945071 bytes once snippet js is counted (920637 without it). The 12.000 ms diff lead does not offset that. This is not Dioxus desktop.

Architecture lesson: a small lead on one slow screen does not outweigh a failed optimizer and a larger page.
