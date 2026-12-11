# Proposal: Local model clients

## Why

A profile can name a local model. The core cannot call Ollama or llama.cpp yet. Phase 3 slice P3-5 is that call.

On 2026-12-10 Zachary asked for the option best for long-term success; Dev Tech Lead selected option C (ureq 3, sync).

## What changes

The core calls one local HTTP server. The host must be `127.0.0.1` or `::1`. Any other host fails closed. TLS 1.3 offers only `X25519MLKEM768` (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). A missing fallback follows R-MDL-6. The client does not name a weight file.

## Capabilities

- New: `local-model-clients`: R-MDL-1, R-MDL-6, R-OFF-1, R-NFR-1, and R-NFR-2.

## Appetite

One product slice. Tests use a fake local server.

## No-gos

- No other slice.
- No weight file name, open, or download.
- No public host.
- No startup network call.
- No async runtime.
- No native-tls.
- No signing. Audit signing stays hybrid Ed25519+ML-DSA-65 (ADR-0015). This slice does not sign.
- No classical TLS fallback.

## Impact

One sync HTTP client in `meldi-core`. Dev Security reviews this change because it opens TLS.
