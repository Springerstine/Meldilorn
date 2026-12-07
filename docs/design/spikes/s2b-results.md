# Spike S2b results

- Status: measured. ADR-0010 accepts Option A (Leptos CSR in a Tauri shell).
- Date: 2026-12-04 (date only).
- Code: `../../../spikes/s2b/`.
- Script: `../../../spikes/s2b/measure-shell.sh`.
- Log: [measure-shell.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/measure-shell.log) at `44e5dcd`. It was produced at `head_sha=2f48ab83ff0c2c7ddde1b20aa24d43de8c709387` and ends with `EXIT:0`.
- Compiler: `rustc 1.100.1`. `CARGO_BUILD_JOBS=2`.
- Decision: Option A (Leptos CSR in a Tauri shell). ADR-0010 is ACCEPTED. The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded. The card text is in that ADR. The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit".

Targets below are PROPOSED. This spike records measurements.

## Round 6 rerun (b964b02)

Round 6 rerun (b964b02): failed (Tauri build EXIT:101, gdk-3.0 missing; wasm-opt EXIT:127, not installed). Not a measurement. Its logs are in `spikes/s2b/logs/r6-failed-rerun-b964b02/`.

## How the shell run works

The same Tauri release shell loads option A, then option C, three times. The order is A, C, A, C, A, C ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).

- Option A: Leptos client-side render.
- Option C: Dioxus web/wasm in that same shell.
- Option B: Dioxus desktop. This spike did not build it. `spikes/s2b/dioxus-app/src/main.rs` line 16 is a `compile_error!`.

Each load drops its first loop. Each load then records 10 runs. A run times one pan step and one diff switch. `performance.now()` wraps the update and `getBoundingClientRect`. Paint is not timed. Every load in the summary reports `timer_resolution_ms=1.000`. That is the smallest positive step the page observed.

After each recorded step the page checks that the `#camera` transform changed and that 2000 diff rows exist. The summary script exits if a run fails that check. The shell log ends with `EXIT:0`.

That passing log does not store the camera transform from before the pan. `spikes/s2b/leptos-app/src/measure.rs` and `spikes/s2b/dioxus-app/src/measure.rs` are Rust source. They do not run as Rust in the measured pages. The measured pages run as WebAssembly in the Tauri webview. `measure-shell.sh` runs on the host. The wasm that produced the passing log does not send `camera_before`. The current source and the summary script require that string and exit if it is empty. This round did not re-run the timings. The table below comes from the passing log whose `head_sha` is `2f48ab83ff0c2c7ddde1b20aa24d43de8c709387`.

The window log shows all six URLs ([tauri-shell-run.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-run.out) at `44e5dcd`). The measure log prints `page_load_proved=A,C,A,C,A,C`.

## Tauri shell results

Source: [tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`. Raw lines: [tauri-shell-samples.jsonl](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-samples.jsonl) at `44e5dcd`.

These medians and p90 values pool the 30 recorded runs of each option. The first loop of each load is not in the pool.

| Measure | A. Leptos in Tauri | C. Dioxus web in Tauri |
|---|---|---|
| Pan, one step, ms | count 30, min 6.000, median 6.000, p90 7.000, max 8.000 | count 30, min 7.000, median 7.000, p90 7.000, max 8.000 |
| Diff render (pre-aligned rows, no diff algorithm), ms | count 30, min 132.000, median 136.500, p90 148.000, max 160.000 | count 30, min 120.000, median 124.500, p90 129.000, max 138.000 |

The release ELF is `11408472` bytes ([tauri-release-bytes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-release-bytes.txt) at `44e5dcd`).

Tauri process VmHWM at 3 seconds is `176124` kB ([tauri-vmhwm-3s.status](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-vmhwm-3s.status) at `44e5dcd`). Chrome memory is a different process. Do not compare the two high-water marks.

## Page weight

The shell size logs add the wasm-bindgen wasm file and the glue js file. They do not add Dioxus snippet js.

| Option | wasm bytes | glue js bytes | wasm + glue js |
|---|---|---|---|
| A. Leptos | 714519 | 35918 | 750437 |
| C. Dioxus web | 861436 | 59201 | 920637 |

Logs at `44e5dcd`: [leptos-sizes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/leptos-sizes.txt), [dioxus-web-sizes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-web-sizes.txt).

`spikes/s2b/count-page-weight.sh` stats the same dist folders. Its log is [page-weight-snippets.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/page-weight-snippets.txt) at `44e5dcd`. The wasm bytes match the table. Leptos has no snippet js, so the weight stays 750437. Dioxus snippet js is 24434 bytes across 5 files. The Dioxus weight with those files is 945071. Option A is 170200 bytes lighter on the glue files (920637 minus 750437) and 194634 bytes lighter with the snippets (945071 minus 750437).

Leptos `wasm-opt` exited 0 and wrote `237725` bytes ([leptos-wasm-opt.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/leptos-wasm-opt.out) at `44e5dcd`, [leptos-sizes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/leptos-sizes.txt) at `44e5dcd`). The page does not load that file. Dioxus `wasm-opt` exited 1. The log quotes:

```
[parse exception: invalid code after misc prefix: 17 (at 0:465314)]
Fatal: error parsing wasm
```

Source at `44e5dcd`: [dioxus-web-wasm-opt.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-web-wasm-opt.out). The size log says `wasm_opt_bytes=missing`. A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified.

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

Logs at `44e5dcd`: [browser-leptos.json](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-leptos.json), [browser-leptos.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-leptos.out) (`EXIT:0`), [browser-dioxus-web.json](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-dioxus-web.json), [browser-dioxus-web.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-dioxus-web.out) (`EXIT:0`). Both JSON files record `headSha` `2f48ab83ff0c2c7ddde1b20aa24d43de8c709387`.

This is not a WCAG 2.2 AA claim (https://www.w3.org/TR/WCAG22/). A screen reader was not run.

## Root workspace after the move

Spike S2b is not a member of the root workspace. [root-workspace.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/root-workspace.log) at `44e5dcd` records `head_sha=ace4578aff4309a32df908b3484e5660498ecc05`.

- `grep -n spike-s2b Cargo.lock` wrote no matching lines and exited 1 ([root-lock-s2b-grep.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/root-lock-s2b-grep.txt) at `44e5dcd`).
- `cargo build --workspace` exited 0 ([root-build.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/root-build.out) at `44e5dcd`).
- `cargo test --workspace` exited 0 ([root-test.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/root-test.out) at `44e5dcd`).
- `cargo clippy --workspace --all-targets -- -D warnings` exited 0 ([root-clippy.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/root-clippy.out) at `44e5dcd`).

## Logs

The copies of `measure-shell.log` and `supply-check.log` committed in `ace4578` had absolute paths replaced before that commit. Those two files are not raw. This round does not edit a log after the run.

One shell run started before the script was committed. Its log is [measure-shell-aborted-before-commit.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/measure-shell-aborted-before-commit.log) at `44e5dcd`. A later run loaded every page and wrote samples, then exited 1 because the first page URL had no `load=1`. That log is [measure-shell-page-load-grep.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/measure-shell-page-load-grep.log) at `44e5dcd`. The numbers in the table above come from the passing log only.

## Not measured

- A screen reader.
- Paint time. The timer stops at forced layout.
- GPU frame time. The Tauri log reports `libEGL warning: DRI3 error`.
- Dioxus desktop.
- A cold build in this round. The release commands in `measure-shell.log` reused the existing target directories.

## Pan jump

Commit `39d38599aa22b5fe0ce6c2d6e3b2d54e291cf0b7` added [tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) with pan medians of 0.000 ms and 2.000 ms. `git log -S median=0.000 -- spikes/s2b/logs/tauri-shell-summary.txt` names that commit. Commit `2f48ab8` did not change the file. The summary at `44e5dcd` records 6.000 ms and 7.000 ms. A likely cause is that the later script shows the diff and then mounts the graph again before the next pan, so the forced layout includes that remount. The earlier script panned a graph that stayed mounted. The 6.000 ms and 7.000 ms medians differ by one 1.000 ms timer tick. Treat the pan step as a tie.

## Recommendation

ADR-0010 accepts Option A (Leptos CSR in a Tauri shell). The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded.

The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit". Dev Tech Lead's best-fit pick on that delegation is Option A. That sentence is the Tech Lead's pick. It is not the question-card pick.

Option A pros: Tauri documents a Leptos setup (https://v2.tauri.app/start/frontend/leptos/). The page is 170200 bytes lighter on the glue files, and 194634 bytes lighter with Dioxus snippet js. `wasm-opt` exited 0. The pan step ties option C within one 1.000 ms tick (6.000 versus 7.000).

Option A cons: diff render is 12.000 ms slower (136.500 versus 124.500). 12.000 / 124.500 is 0.096, about 9%.

Why not C: `wasm-opt` exited 1 with `invalid code after misc prefix: 17` ([dioxus-web-wasm-opt.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-web-wasm-opt.out) at `44e5dcd`). A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified. The bundle is larger. The diff lead is too small to matter. Both medians exceed 120 ms for 2000 rows.

Why not B: `compile_error!` at `dioxus-app/src/main.rs:16` gates the desktop build because of the `glib` 0.18.5 advisory. The desktop renderer was not built.

Lesson: when the measured options are near a tie, pick the one with fewer open problems and the better-documented path. Fix the shared bottleneck by design.

Follow-up: the diff view needs row virtualization. Render only the visible rows. Both options exceed 120 ms. This spike does not implement it. The product build should not call `__TAURI_INTERNALS__`. That name is an internal API. This note does not change the spike. See `../../follow-ups.md`.

## Option A: Leptos CSR in Tauri

Pros: Tauri documents a Leptos setup. The page weight is 750437 bytes. `wasm-opt` exited 0. The pan median of 6.000 ms is one timer tick from option C.

Cons: The diff-render median was 136.500 ms, 12.000 ms slower than option C. Headless first render is one noisy sample.

Architecture lesson: when the measured options are near a tie, pick the path with fewer open problems. The shared diff cost needs virtualization, not a framework change.

## Option B: Dioxus desktop

Pros: none measured in this spike.

Cons: The desktop feature does not compile. The spike stops it with `compile_error!` at `dioxus-app/src/main.rs:16`. The root `Cargo.lock` still contains `glib` 0.18.5 from spike S2 ([dioxus-desktop-glib-tree.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-desktop-glib-tree.out) at `44e5dcd`). That crate version is not what stops the s2b build. The s2b lock's `glib` crate is 0.22.11 because the desktop feature is not a dependency.

Architecture lesson: a security gate belongs in the build, as a compile error, so a later run cannot treat the blocked target as measured.

## Option C: Dioxus web in Tauri

Pros: The same shell loaded this page between the Leptos loads. The diff-render median was 124.500 ms.

Cons: `wasm-opt` exited 1 with `invalid code after misc prefix: 17`. A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified. The page weight is 945071 bytes once snippet js is counted (920637 without it). The 12.000 ms diff lead does not offset that. This is not Dioxus desktop.

Architecture lesson: a small lead on one slow screen does not outweigh a failed optimizer and a larger page.
