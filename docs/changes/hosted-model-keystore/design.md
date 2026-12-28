# Design: Hosted model key store and client

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-28.
- Related: R-MDL-2, R-MDL-6, R-OFF-3, R-OFF-5, R-SAFE-5. ADR-0020. ADR-0023 is ACCEPTED.

## 4. Proposed design

### 4.2 Components and responsibilities

Wave 0 freezes the contracts. Wave 2-A fills `meldi-keystore`. Wave 2-B fills the hosted client, the fail-closed TLS check, and the `offline_only` gate. Wave 2-C fills the hosted model kind on the profile, the shell, and the UI controls, plus DA-P51-10.

`meldi-core` owns the ports and the DTOs. `meldi-keystore` owns the OS backends. `meldi-local` owns the hosted client. The shell is the composition root. The page does not link the password store.

### 4.3 Interfaces and contracts

`KeyName` form: `provider/profile`, such as `openai/home`. Providers: `openai`, `anthropic`. Bedrock is refused.

`KeystorePort`: `put`, `get`, `delete`.

`HostedKind`: `openai`, `anthropic`. `LocalKind` stays `ollama` and `llama_cpp`.

`HostedModelRef`: `kind`, `name`, `key_name`.

`HostedModelPort::complete`.

`require_hosted_tls(tls13, group)`: TLS 1.3 and `X25519MLKEM768` only.

`allow_hosted_call(offline_only)`: offline only refuses the call.

### 4.4 Data and state

Frozen hosted model JSON keys: `kind`, `name`, `key_name`. Example: `{"kind":"openai","name":"gpt-test","key_name":"openai/home"}`. `schema_version` stays 0. Wave 2-C writes the codec. The profile file holds the key name only.

### 4.5 Error handling

A bad key name is `KeystoreError::BadName`. A missing PQ group is `HostedClientError::ClassicalFallback`. An offline-only profile is `HostedClientError::OfflineOnly`. Wave 0 stubs return `Stub`.

### 4.6 Security and privacy

Debug output redacts secret bytes, hosted prompts, and model names. Logs hold the key name only. OS keychain crates that need `unsafe` stay inside `meldi-keystore`. Project crates keep `#![forbid(unsafe_code)]`. No custom `unsafe`.

## 5. Alternatives considered

ADR-0023 Option A is the accepted path. A private key file and a prompt on each run were refused.

## 6. Testing and acceptance

Each EARS criterion in `specs/hosted-model-keystore/spec.md` has a Wave 0 test on the stub, or a Wave 2 test after the fill.

## 8. Risks and open questions

The merge re-exports the core ports from `lib.rs` and wires `demo.rs` and the page.

Linux hosted TLS loads PEM roots only from `/etc/ssl/certs/ca-certificates.crt`, `/etc/pki/tls/certs/ca-bundle.crt`, and `/etc/ssl/cert.pem`. If none of those files exists, the hosted call fails closed. This client does not load the native OS trust store.
