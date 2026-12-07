# Product-build follow-ups

- Status: the diff-view item stays open. L-4 stays a required pattern. Two items are closed for product code.
- Date: 2026-12-05 (date only)
- Owner: Dev Design. Reviewers: Dev Architect, Dev Security.
- Source: ADR-0010 (ACCEPTED 2026-12-04). The spike code stays as measured.

This list does not change the spike. Closed items stay in this file so the spike note remains. The product build still carries the open item.

## L-4. mktemp pattern (parent shell)

- Status: required. The product scripts follow this pattern. This item is not closed.
Create the temp directory with `mktemp -d` in the parent shell. Set the path variable in that shell. Install the exit trap in that shell. Pass the directory into the helper as an argument. The trap removes only that path.

A command substitution runs in a subshell. A path set only in that subshell is gone when the helper returns. The trap then removes nothing. Spike S2b hit that bug in `spikes/s2b/measure-shell.sh` and `spikes/s2b/measure-builds.sh`. The parent shell now owns the path. The product build uses the same pattern.

## `__TAURI_INTERNALS__` internal API

- Status: closed for product code (2026-12-05).
The product page calls `window.__TAURI__.core.invoke`. `withGlobalTauri` exposes that name. The config reference is https://v2.tauri.app/reference/config/#withglobaltauri. The product source does not call `window.__TAURI_INTERNALS__`. The spike still calls the internal name in `spikes/s2b/leptos-app/src/measure.rs` and `spikes/s2b/dioxus-app/src/measure.rs`. This note does not change the spike.

## gitleaks version not recorded

- Status: closed for product code (2026-12-05).
The product secret scan prints `gitleaks version` in the scan log before the scan. The command is `app/ci/run-gitleaks.sh`. The release is v8.30.1 (https://github.com/gitleaks/gitleaks/releases/tag/v8.30.1). The S2b scan logs under `spikes/s2b/logs/` do not record that version. This note does not rerun those scans.

## Diff-view row virtualization

- Status: open.
The diff view renders only the visible rows. Spike S2b mounted 2000 pre-aligned rows. Both options exceed 120 ms. Leptos median 136.500 ms. Dioxus web median 124.500 ms. ADR-0010 keeps that consequence. This note does not change the spike. This scaffold does not implement virtualization.
