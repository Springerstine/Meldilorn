# Spike S2b

This folder compares three UI options on the same two screens.

- Option A: Leptos client-side render inside the Tauri shell in `tauri-shell/`.
- Option B: the Dioxus desktop renderer. That feature stays off. `dioxus-app/src/main.rs` stops the build with `compile_error!`.
- Option C: Dioxus web inside the same Tauri shell. It is not the desktop renderer.

The measured result is `docs/design/spikes/s2b-results.md`. ADR-0010 accepts Option A, Leptos CSR in a Tauri shell.

Run `spikes/s2b/measure-shell.sh` from the repo root. That script writes `spikes/s2b/logs/measure-shell.log`. It refuses a dirty git tree. `spikes/s2b/measure-builds.sh` records cold and incremental builds. It is not the shell comparison.
