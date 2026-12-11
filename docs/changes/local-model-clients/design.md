# Design: Local model clients

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: R-MDL-1, R-MDL-6, R-OFF-1, R-NFR-1, R-NFR-2. `docs/design/phase3-build-plan.md` P3-5. ADR-0017.

## 4. Proposed design

### 4.2 Components and responsibilities

`LocalClient` is a sync ureq 3 agent (https://docs.rs/ureq/3.6.0/ureq/tls/struct.TlsConfigBuilder.html#method.unversioned_rustls_crypto_provider). `new` builds the agent. It does not send a request. `with_timeout` sets the request budget. The default is 2 seconds. `complete` checks the host, then posts one body.

### 4.3 Interfaces and contracts

The host must be `127.0.0.1` or `::1`. `localhost` is not in that list. A blocked host returns `HostBlocked`. The error text is fixed. It does not repeat the host. Loopback may use plain http. Any TLS connection is post-quantum only. The caller supplies the TLS root certificates with `with_tls_roots`. The slice does not ship a root store. An https call with no roots returns `TlsRootsMissing` before a socket opens. The agent sets `max_redirects` to 0. A 3xx response is `Unreachable`. The agent sets `proxy` to none. It does not read proxy variables. The response body cap is 16 MiB. That cap is an upper bound. `with_body_limit` allows a smaller value. A value above 16 MiB is `BodyLimit`. A body over the chosen cap is `BodyTooLarge`. `BodyTooLarge` does not run a fallback.

Ollama uses `POST /api/generate`. llama.cpp uses `POST /v1/chat/completions`. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp.

A non-200 response is unreachable. When `fallback_model` is `Some`, the client posts again with that model name. When it is `None`, the client returns `Unreachable`. The client does not invent a model name.

A refused connection, a timeout, and a non-200 status are `Unreachable` on http and on https. The named fallback then runs. A TLS handshake failure is `TlsFailed`. The text is `tls negotiation failed`. There is no classical group in the provider.

### 4.5 Error handling

`HostBlocked`, `Unreachable`, `TlsFailed`, `BodyTooLarge`, `BodyLimit`, and `TlsRootsMissing` hold no URL and no secret.

### 4.6 Security and privacy

The rustls provider sets `kx_groups` to `[X25519MLKEM768]` (https://docs.rs/rustls/0.23.48/rustls/crypto/struct.CryptoProvider.html). The cipher suites are `TLS13_AES_256_GCM_SHA384` and `TLS13_CHACHA20_POLY1305_SHA256`. The crypto provider is aws-lc-rs. This slice does not use the ring provider. Audit signing stays hybrid Ed25519+ML-DSA-65 (ADR-0015). This slice does not sign.

## 6. Testing and acceptance

Each EARS criterion in `specs/local-model-clients/spec.md` names a test in `app/meldi-core`.
