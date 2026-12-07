# ADR-0018: Laya confidence measure

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Decider: Zachary
- Owner: Dev AI Harness. Reviewers: Dev Architect
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0003. Spike S1b. PRD R-MDL-3. `../changes/spike-s1b-laya-parity/result.md`.
- **Selected option (not the team pick).** Zachary selected the card outcome 'keep the Rust entropy formula, gate parity on probabilities only'. Source: Dev Tech Lead transcript 65e1fda1-282c-424b-9652-cf5208c17f83, card at 5:02:49 PM CST (options listed at 5:02:46 PM CST). The team pick was option A, 'Match Python exactly'. Zachary typed no words about this decision.

## Context and problem

Spike S1b compared `laya` 0.5.7 with the Rust candle runner. The probability rows match inside the PROPOSED absolute tolerance `0.001`. The `noul` confidence numbers do not. Python publishes `max(P(true), 1 - P(true))` for a `noul` question. The Rust runner publishes `1 - H(p) / ln(k)` for every question type. The clamp before the log is `1e-12`.

## Decision drivers

- The owner decides the published confidence measure.
- A deliberate difference needs a name and a version.
- The parity gate stays on probabilities. The tolerance stays `0.001` and PROPOSED.

## Options

### Option A

Match Python `max(P, 1-P)` exactly.

- Pros: The published confidence matches the Python package.
- Cons: The runner then uses two confidence formulas.

### Option B

Keep the Rust entropy `1 - H(p) / ln(k)`. Gate parity on probabilities only.

- Pros: One formula covers every question type. The parity gate stays on probabilities.
- Cons: The entropy thresholds are not the same as Laya's.

### Option C

Leave the spike as FAIL for now. This costs nothing today. It leaves the Laya path unproven.

- Pros: The original gate stays unchanged.
- Cons: The probability match stays hidden behind the confidence miss.

## Decision outcome

**Selected option (not the team pick).** Zachary selected the card outcome 'keep the Rust entropy formula, gate parity on probabilities only'. Source: Dev Tech Lead transcript 65e1fda1-282c-424b-9652-cf5208c17f83, card at 5:02:49 PM CST (options listed at 5:02:46 PM CST). The team pick was option A, 'Match Python exactly'. Zachary typed no words about this decision.

That card outcome is option B.

## Team detail

The team named the measure `confidence_entropy_v1`. The team set the clamp at `1e-12` before the log. The team put confidence in a separate column. The column note is "intentional difference, owner decision B". The team kept the PROPOSED absolute tolerance at `0.001`. Zachary did not choose these.

## Consequences

- Good: A reader can see the measure name and the owner pick.
- Good: The probability comparison stays the parity gate.
- Bad: A caller who copies a Laya `noul` confidence threshold will misread `confidence_entropy_v1`.

## Architecture lesson

Label and version a deliberate change so nobody mistakes it for a bug.
