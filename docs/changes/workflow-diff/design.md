# Design: Workflow graph and visible diff

- Status: Draft.
- Date: 2026-12-11.
- Related: ADR-0010. R-UI-2. R-WF-1. R-WF-2. R-WF-4. P3-10.

## 4. Proposed design

A workflow is a list of steps and edges. One step can be an agent loop. The loop may call only the tools in its list. Each call uses one step of its budget. A call past the budget fails. The graph shows the current step. Pause blocks the next call. Stop clears the current step.

The diff fixture has 2001 pre-aligned rows. That is larger than the 2000-row S2b check. `visible_diff` copies only the window. The page screen stores that window, not the full fixture.

## Slice limits

This slice caps a workflow at 32 nodes. A step budget above 64 is refused. The diff window copies at most 64 rows. The fixture in this slice has 2001 rows. These caps are slice limits. They are not product targets.

## Measurement

One host run of `visible_diff` on 2001 rows, start 10, window 24, took 4 microseconds. The test printed `measured_visible_diff_us=4`. This is one sample. It is not a median. It is not a product target. The S2b medians stay in ADR-0010.
