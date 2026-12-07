# Proposal: Spike S2, Leptos and Dioxus

## Why

ADR-0007 leaves the UI framework open until a short spike. Q23 asks, if Dioxus is the pick, whether the desktop shell is Dioxus desktop or a Tauri wrapper. This spike builds the same tiny screen in both frameworks and records measurements.

## What changes

- A shared screen-text crate.
- A minimal Leptos app and a minimal Dioxus app.
- A result note with build time, binary size, the dev loop, and the desktop path.
- A recommendation for Q23. That recommendation is Team detail. The card answer is in `result.md`.

## Capabilities

- New: `ui-spike`: one shared screen in two Rust UI frameworks.

## Appetite

One short spike. Stop when both apps have a measured build or a recorded build failure (Q19).

## No-gos

- Do not pick the framework in ADR-0007. That pick stays with Zachary.
- Do not build the product profile editor or the 3-node graph in this time box. ADR-0007 lists that larger screen. This spike records only the tiny shared screen.
- Do not add a network call at start.
- Do not publish crates (Q24).

## Impact

Spike crates and docs. No product UI. Dev Security should review the commit because it adds UI framework dependencies. The apps do not listen on a public address. The Dioxus dev server, when used, binds localhost.
