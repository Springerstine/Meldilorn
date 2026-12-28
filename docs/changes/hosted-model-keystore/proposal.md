# Proposal: Hosted model key store and client

## Why

ADR-0023 is ACCEPTED. The first hosted slice needs a frozen contract for the OS password store, the hosted model kind, and the hosted client TLS check. Wave 0 freezes those contracts so later workers can fill the stubs.

## What changes

The workspace gains the stub crate `meldi-keystore`. The core gains a key-store port, a hosted profile module, and a hosted client port. The profile contract stores a hosted kind and a key name. The hosted client refuses a call when the profile is offline only, and when TLS is not TLS 1.3 with `X25519MLKEM768`.

## Capabilities

- New: `hosted-model-keystore`: R-MDL-2, R-MDL-6, R-OFF-3, R-OFF-5, R-SAFE-5.

## Appetite

One contract-freeze wave. One new crate. No OS password-store library in this wave.

## No-gos

- No full keystore, hosted client, or UI.
- No Bedrock.
- No secret value in a profile file or a log.
- No core dependency on `meldi-keystore`.
- No GitHub Actions or CI change.
- Wave 0 does not wire `demo.rs`, full `lib.rs` re-exports, or the page.

## Impact

`meldi-core`, `meldi-store`, `meldi-local`, `meldi-keystore`, `meldi-shell`, and `meldi-ui`. Dev Security reviews the password store and the hosted TLS path.
