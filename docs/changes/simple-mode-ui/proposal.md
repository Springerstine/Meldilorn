# Proposal: Simple mode UI

## Why

The owner needs a plain page for profiles. The page must not reach the model client or the file store. Phase 3 slice P3-6 is that page.

## What changes

Simple mode shows a profile list and a profile editor. Each control has a plain label and one sentence of help. The page does not show a graph. The page calls only `UiPort`.

## Capabilities

- New: `simple-mode-ui`: R-UI-1, R-UI-3, and R-UI-4.

## Appetite

One product slice. The page stays in the existing desktop shell.

## No-gos

- No graph.
- No new listener.
- No model client in the page crate.
- No file store in the page crate.
- No new external crate.
- This slice does not sign.

## Impact

One page in `meldi-ui` and one trait in `meldi-core`. Dev Design reviews the labels.
