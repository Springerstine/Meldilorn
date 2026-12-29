# Math module image inputs

This integrator run did not fetch Lean or Mathlib.

PQ probe (TLS 1.3 and `X25519MLKEM768` only, fail closed):

- `cache.mathlib.org`: handshake succeeded with TLS 1.3 and `X25519MLKEM768`.
- `releases.lean-lang.org`: handshake succeeded with TLS 1.3 and `X25519MLKEM768`.
- `elan.lean-lang.org`: handshake succeeded with TLS 1.3 and `X25519MLKEM768`.
- `objects.githubusercontent.com`: handshake succeeded with TLS 1.3 and `X25519MLKEM768`.
- `github.com`: PQ-only handshake failed. A classical TLS 1.3 handshake succeeded. This run did not use that fallback.
- `lakecache.blob.core.windows.net`: PQ-only handshake failed.

Lean toolchains redirect from `releases.lean-lang.org` to GitHub.
Mathlib source lives on GitHub. GitHub did not complete a PQ-only handshake.
This run did not download Lean, Mathlib, or the Mathlib cache.

No `lean-toolchain` pin was obtained. No Mathlib commit was obtained.
The measurement spike did not run. The benchmark did not run.
