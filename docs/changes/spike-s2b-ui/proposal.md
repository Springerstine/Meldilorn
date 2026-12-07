# Proposal: Spike S2b, graph and diff screen

## Why

Spike S2 compared a tiny screen. It did not build the graph or the diff. ADR-0007 names that harder screen. **Selected option (not the team pick).** The card text is "Decide after the graph test". The card was answered at 5:22:55 PM CST on Nov 29, 2026. Team detail (Dev Tech Lead summary): "Decide after the graph and diff screen test in both."

## Where the spike lives

The code is `../../../spikes/s2b/`. The measured result is `../../design/spikes/s2b-results.md`. This folder does not pick a framework.

## What changes

This folder does not change the product. The spike in `../../../spikes/s2b/` builds the same graph view, the same diff view, and a basic accessibility check in both frameworks. **Selected option (team-pick status not recorded).** The card text is "Keep the accessibility check in the graph and diff test." The card was answered at 5:33:09 PM CST on Nov 29, 2026. The check stays in that test. It is not a separate spike. The later spike records repeated cold builds and warm builds. It keeps the logs. It records optimized wasm sizes so the numbers can be compared.

## Capabilities

- New: `ui-spike-s2b`: the same graph view, diff view, and basic accessibility check in Leptos and in Dioxus.

## Appetite

A short spike (Q19, https://basecamp.com/shapeup/1.5-chapter-06). This folder does not set a day count.

## No-gos

- No code in this change.
- Do not pick Leptos or Dioxus. A recommendation here is Team detail. The card answers are above.
- Do not publish crates (Q24).
- Do not start the Python sidecar from spike S1.
- `ort-backend` stays off by default.
- Do not treat Dev Architect's recommendation as a decision.

## Impact

Docs only. Dev Security review for this folder: no. A later desktop build may need a review.

Update (2026-12-04): ADR-0010 accepts Option A. The no-go above is the rule for this spike. It is not the current decision.
