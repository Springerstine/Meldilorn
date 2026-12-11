# Proposal: Workflow graph and visible diff

## Why

Advanced mode needs a workflow graph and a text diff. Spike S2b showed a diff of 2000 rows. The follow-up is to render only the visible rows. This slice does that work.

## What changes

The core holds the graph and the visible window. The page renders that window. The page does not take the store.

## Capabilities

- New: `workflow-diff`: R-UI-2, R-WF-1, R-WF-2, R-WF-4.

## Appetite

One product slice. The fixture is larger than 2000 rows. No new external crate.

## No-gos

- No listener.
- No network.
- No crypto change.
- No new external crate.
- The S2b medians are not a product target.

## Impact

One module in `meldi-core` and one screen in `meldi-ui`.
