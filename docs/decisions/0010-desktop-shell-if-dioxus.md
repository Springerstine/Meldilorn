# ADR-0010: Desktop shell after the framework pick

- Status: ACCEPTED (2026-12-04, date only)
- Date: 2026-12-04 (date only).
- Owner: Dev Design. Reviewers: Dev Architect, Dev Networking.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0007, Q2, Q23, `../changes/spike-s2-ui/result.md`, `../changes/spike-s2b-ui/`.
- **Zachary's pick: Option A, Leptos CSR in a Tauri shell.**
- Decision: The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded.
- Card question: "How should I finish the Meldilorn framework spike (PR 3, commit b954ecbb)?"
- Selected option: "Choose Leptos and merge b954ecbb now".
- PR #3 merged as `9bf8ae9597c2261a5605e872323bb5a48cbe1074` (`9bf8ae9`).
- Earlier delegation (2026-12-01T01:05:00Z): "Go with best fit". Dev Tech Lead mapped that reply to Option A. That mapping is not the question-card pick.
- File name: this ADR is still `0010-desktop-shell-if-dioxus.md`. The heading title changed. A file rename is a separate decision. This ADR does not rename the file.

## Context and problem

Q2 picked a Tauri wrapper around the Rust UI. Q23 asks a follow-up: if the framework pick is Dioxus, does the desktop app use Dioxus desktop or the Tauri wrapper? Spike S2 built a tiny screen. It did not build the graph or the diff. **Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both."

## Decision drivers

- The product needs one desktop story (Q2, PRD R-UI-5, P1).
- The owner accepted Option A. The measured comparison stays in this ADR.
- The measured shell had to work for a Leptos page.
- Spike S2 did not measure a graph screen or a diff screen.

## Options

Spike S2b measured two pages inside one Tauri release shell. The result is `../design/spikes/s2b-results.md`. The log [measure-shell.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/measure-shell.log) was produced at `head_sha=2f48ab83ff0c2c7ddde1b20aa24d43de8c709387` and records `EXIT:0`. Those bytes are at `44e5dcd`.

### Measured

- The shell loaded A, C, A, C, A, C. The window log shows `load=1` through `load=6` ([tauri-shell-run.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-run.out) at `44e5dcd`).
- Each load dropped its first loop, then recorded 10 runs. Across loads, each option has 30 pan samples and 30 diff samples ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Each recorded run checked that the `#camera` transform changed and that 2000 diff rows exist. The summary script exits if a check fails. The shell log ends with `EXIT:0` ([measure-shell.log](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/measure-shell.log) at `44e5dcd`).
- `performance.now()` wraps the update and `getBoundingClientRect`. Paint is not timed. Every load reports `timer_resolution_ms=1.000` ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Pan, one step: Leptos median 6.000 ms (p90 7.000). Dioxus web median 7.000 ms (p90 7.000) ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Diff render (pre-aligned rows, no diff algorithm): Leptos median 136.500 ms (p90 148.000). Dioxus web median 124.500 ms (p90 129.000) ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Page weight in the shell size logs (wasm + glue js only): Leptos 750437 bytes ([leptos-sizes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/leptos-sizes.txt) at `44e5dcd`). Dioxus web 920637 bytes ([dioxus-web-sizes.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-web-sizes.txt) at `44e5dcd`). Those logs do not count Dioxus snippet js. [page-weight-snippets.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/page-weight-snippets.txt) stats the same wasm bytes and adds the snippet js: Dioxus web 945071 bytes, Leptos still 750437 bytes.
- The later pan step includes a graph remount. See the note under Option A.
- Headless Chrome timings are a separate run ([browser-leptos.json](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-leptos.json) and [browser-dioxus-web.json](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/browser-dioxus-web.json) at `44e5dcd`). Accessibility and first render were measured only there. The headless first-render value is one sample and is noise. Chrome VmHWM and the Tauri process VmHWM are not comparable. The Tauri VmHWM was read at 3 seconds (`176124` kB) ([tauri-vmhwm-3s.status](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-vmhwm-3s.status) at `44e5dcd`).

### Not measured

- Dioxus desktop. `spikes/s2b/dioxus-app/src/main.rs` line 16 is `compile_error!`. The root `Cargo.lock` contains `glib` 0.18.5 from spike S2 ([dioxus-desktop-glib-tree.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-desktop-glib-tree.out) at `44e5dcd`). The s2b lock's `glib` crate is 0.22.11 because the desktop feature is not a dependency of that workspace.
- A screen reader.
- Paint time.
- GPU frame time.

### Option A: Leptos CSR in Tauri

**Plain summary:** The desktop app is Tauri around the Leptos page. This is the decision.
- Pros: Tauri documents a Leptos setup (https://v2.tauri.app/start/frontend/leptos/). The page is lighter by 170200 bytes on the glue files (750437 versus 920637) and by 194634 bytes once Dioxus snippet js is counted (750437 versus 945071). `wasm-opt` exited 0 for this wasm ([leptos-wasm-opt.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/leptos-wasm-opt.out) at `44e5dcd`). The pan step is a tie with option C: medians 6.000 ms and 7.000 ms, one 1.000 ms timer tick ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Cons: Diff render is 12.000 ms slower (median 136.500 versus 124.500). 12.000 / 124.500 is 0.096, about 9%.
- Pan jump: commit `39d38599aa22b5fe0ce6c2d6e3b2d54e291cf0b7` added the summary with pan medians 0.000 ms and 2.000 ms. `git log -S median=0.000 -- spikes/s2b/logs/tauri-shell-summary.txt` names that commit. Commit `2f48ab8` did not change the file. The summary at `44e5dcd` records 6.000 ms and 7.000 ms: [tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt). A likely cause is that each later run shows the diff and then mounts the graph again, so the next pan's forced layout includes that remount.
- Architecture lesson: when the measured options are near a tie, pick the one with fewer open problems and the better-documented path. Fix the shared bottleneck by design.

### Option B: Dioxus desktop when the framework is Dioxus

**Plain summary:** If Dioxus had won the framework pick, the desktop app would use the Dioxus desktop target. It did not win.
- Pros: none measured in spike S2b.
- Cons: Not built. `dioxus-app/src/main.rs` line 16 is `compile_error!`. That gate stays while `glib` 0.18.5 is the advisory in the root lock (RUSTSEC-2024-0429, patched in `glib` `>=0.20.0`, https://rustsec.org/advisories/RUSTSEC-2024-0429). The tree log shows that crate ([dioxus-desktop-glib-tree.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-desktop-glib-tree.out) at `44e5dcd`). The s2b lock's `glib` crate is 0.22.11 because this feature is not a dependency.
- Why not B: the compile error stopped the build. There is no desktop measurement.
- Architecture lesson: put the security gate in the build so a blocked target cannot be reported as measured.

### Option C: Dioxus web in Tauri

**Plain summary:** The same Tauri shell loads the Dioxus web page.
- Pros: The same binary loaded this page on loads 2, 4, and 6. The diff-render median was 124.500 ms and the p90 was 129.000 ms ([tauri-shell-summary.txt](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/tauri-shell-summary.txt) at `44e5dcd`).
- Cons: `wasm-opt` exited 1. The log quotes `invalid code after misc prefix: 17` ([dioxus-web-wasm-opt.out](https://github.com/Springerstine/meldilorn/blob/44e5dcd09ffac0503898dbe0977f945d77630e67/spikes/s2b/logs/dioxus-web-wasm-opt.out) at `44e5dcd`). A likely cause is a missing wasm feature flag (bulk-memory or reference-types); not verified. The page is larger (945071 bytes with snippet js, 920637 bytes without it).
- Why not C: the optimizer exited 1, and the bundle is larger. The diff lead is too small to matter. Both medians exceed 120 ms for 2000 pre-aligned rows (124.500 and 136.500).
- Architecture lesson: two pages can share one shell. A small lead on one screen does not outweigh an open build problem.

## Shared webview library

Both shells use `wry` for the webview. They are not two webview engines. They are still two app shells: a Tauri package and a Dioxus desktop package. Tauri uses WRY as its webview layer (https://v2.tauri.app/concept/architecture/). The published `dioxus-desktop` 0.7.10 manifest depends on `wry` 0.53.5 (https://crates.io/crates/dioxus-desktop/0.7.10).

## Decision

Option A, Leptos CSR in a Tauri shell.

Decision: The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded.

Card question: "How should I finish the Meldilorn framework spike (PR 3, commit b954ecbb)?"

Selected option: "Choose Leptos and merge b954ecbb now".

PR #3 merged as `9bf8ae9597c2261a5605e872323bb5a48cbe1074` (`9bf8ae9`).

The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit". Dev Tech Lead mapped that reply to Option A. That mapping is not this decision.

The measured gap does not separate the pages by itself. Option A has the documented Tauri path, a lighter page, and a wasm-opt run that exited 0. Option C's diff lead is 12.000 ms on a screen that already takes more than 120 ms. Option B was not built.

Follow-up, not part of this decision. See `../follow-ups.md`.

- The diff view needs row virtualization. Render only the visible rows. Both options exceed 120 ms for 2000 pre-aligned rows (124.500 ms and 136.500 ms). This ADR does not implement that change.
- The product build should not call `__TAURI_INTERNALS__`. That name is an internal API. The spike still calls it. This note does not change the spike.

## Consequences

- Good: one desktop package path. Tauri around the Leptos page.
- Bad: the diff still mounts 2000 rows. Both options exceed 120 ms. The diff view needs row virtualization.
- The Dioxus desktop target stays gated by `compile_error!`.

## Architecture lesson

When the measured options are near a tie, pick the one with fewer open problems and the better-documented path. Fix the shared bottleneck by design.

The webview library can still be the same in more than one shell. The decision is one shell: Tauri. The page framework is Leptos.

## Tech Lead mapping of "Go with best fit"

The earlier delegation (2026-12-01T01:05:00Z) is "Go with best fit".

Dev Tech Lead's mapping of that reply: Option A, Leptos CSR in Tauri. This line is the Tech Lead's pick. It is not the question-card pick.

The question-card pick is in the Decision section. The question card was sent on 2026-12-04 at 10:56 AM CST (16:56 UTC). Zachary Springer answered it no later than 11:32:51 AM CST (17:32:51 UTC); the exact answer time is not recorded.
