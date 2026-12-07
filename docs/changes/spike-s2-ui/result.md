# Result: Spike S2, Leptos and Dioxus

- Spike S2 left the framework pick open (ADR-0007).
- Update (2026-12-04): ADR-0010 accepts Option A. This folder does not make that pick.
- Q23 recommendation is below. That recommendation is Team detail. The card answer is in the Q23 section.

## Screen

Both apps use `spike-s2-screen`. The lines are `Meldilorn` and `Profile: local. Status: offline ready.` Host tests check that. The wasm builds render the same lines. This spike did not build the profile editor, the 3-node graph, or a diff view from ADR-0007.

## Measurements

Compiler: `rustc 1.100.1 (20ddd0171 2026-11-25)`. Release profile. `CARGO_BUILD_JOBS=2`. Linker: gcc.

| Build | Exit | Seconds | Artifact bytes |
|---|---|---|---|
| Leptos wasm, first release build for `wasm32-unknown-unknown` | 0 | 64.686 | 1519285 (`spike-s2-leptos.wasm`) |
| Leptos wasm, one comment line, then rebuilt | 0 | 0.377 | same target |
| Dioxus wasm, first try (missing `minimal` features) | 101 | 25.713 | no wasm file |
| Dioxus wasm, cold directory `target/wasm32-unknown-unknown` removed, then release `--features web` | 0 | 18.678 | 1793117 (`spike-s2-dioxus.wasm`) |
| Dioxus wasm, one comment line, then rebuilt | 0 | 0.278 | same target |
| Dioxus desktop, release `--features desktop`, link failed (`-lxdo` missing) | 101 | 115.353 | no binary |
| Dioxus desktop, after `libxdo` was installed, release link | 0 | 1.326 | 6051424 (`target/release/spike-s2-dioxus`) |

The comment lines were removed after the timing runs.

`cargo leptos watch` and `dx serve` were not run. The dev-loop number is the incremental `cargo build` time above.

## Limits

These build times are not comparable.

- Each timed command ran once.
- The Dioxus wasm time of 18.678 s is not a fully cold build. Earlier failed builds had already compiled many of the same crates.
- The wasm files are the raw release output. `wasm-opt` did not run.

## Follow-up spike S2b (proposed)

Build the same graph view, the same diff view, and a basic accessibility check in both frameworks. See `../spike-s2b-ui/`. **Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both." This folder does not start that code.

## Desktop path

- Leptos has no desktop renderer in this spike. Q2 already names a Tauri wrapper (https://v2.tauri.app/). This spike did not build a Tauri app.
- Dioxus desktop did link on this Linux host after these packages were present: GTK 3, WebKitGTK 4.1, OpenSSL headers, and `libxdo`. The first link failed only on `-lxdo`.
- A Tauri shell on Linux also needs a system webview. This spike did not measure that install.

## Q23 recommendation

This folder defers the framework pick to spike S2b. Update (2026-12-04): ADR-0010 accepts Option A. This folder does not make that pick.

Dev Architect recommended Leptos CSR in Tauri. At the time of this spike, that recommendation was not a decision. The final comparison is S2b.

**Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both." The recommendation in this folder is Team detail. Update (2026-12-04): ADR-0010 accepts Option A.
