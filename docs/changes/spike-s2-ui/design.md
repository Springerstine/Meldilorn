# Design: Spike S2

## Screen

Both apps show two lines from `spike-s2-screen`:

- Title: Meldilorn
- Status: Profile: local. Status: offline ready.

The host build prints the lines. The wasm build renders them in a `main` element. Neither app calls the core. The product UI will use `UiPort` (ADR-0006, ADR-0007). These spike apps have no core to call.

## Compare

Record only measured values:

- Release build time of each wasm target.
- Size of the release wasm file.
- Time for one incremental rebuild after a one-line change. That is the dev loop this spike measures.
- Desktop: try the Dioxus desktop feature. Leptos has no desktop renderer. Its desktop path is a Tauri wrapper (Q2). Q23 stays open.

## Recommendation

`result.md` states a recommendation for Q23. That recommendation is Team detail. ADR-0007 is not edited into an accepted framework pick.

## License

Leptos 0.8.23 is MIT on crates.io. Dioxus 0.7.10 is MIT OR Apache-2.0. The spike crates stay `Apache-2.0 OR MIT`. MIT dependencies are allowed in that crate. This is not a new license for the project.
