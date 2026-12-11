# Spec Delta: local-model-clients

## Purpose

The core calls Ollama and llama.cpp on loopback. Sources: https://ollama.com/ and https://github.com/ggml-org/llama.cpp. The call is sync. TLS uses rustls (https://docs.rs/rustls/0.23.48/rustls/crypto/aws_lc_rs/kx_group/static.X25519MLKEM768.html).

## ADDED Requirements

### Requirement: A fake local server answers

WHEN the profile uses a local model, THE SYSTEM SHALL send one HTTP request to a loopback server. THE SYSTEM SHALL read the response.

#### Scenario: One answer

- WHEN the fake server is on `127.0.0.1`
- THEN `a_fake_local_server_answers_one_request` passes
- AND the path is `/api/generate`
- WHEN the kind is llama.cpp
- THEN `llama_cpp_uses_the_chat_path` passes
- AND the path is `/v1/chat/completions`

### Requirement: Other hosts are blocked

WHEN the host is not `127.0.0.1` or `::1`, THE SYSTEM SHALL fail closed. THE SYSTEM SHALL NOT call that host.

#### Scenario: Blocked host

- WHEN the base is `http://example.com`
- THEN `only_loopback_hosts_are_allowed` passes
- AND the result is `HostBlocked`
- AND the error text does not contain the host

### Requirement: A missing fallback follows R-MDL-6

WHEN a model is unreachable, THE SYSTEM SHALL show an error. THE SYSTEM SHALL use a fallback model only when the profile names one.

#### Scenario: Named fallback

- WHEN the primary model is unreachable
- AND the profile names a fallback model
- THEN `a_named_fallback_runs_after_the_primary_fails` passes
- AND the answer says the fallback was used

#### Scenario: No fallback

- WHEN the primary model is unreachable
- AND the profile names no fallback
- THEN `a_missing_fallback_is_an_error` passes
- AND the result is `Unreachable`
- AND the client calls the server once

### Requirement: TLS is post-quantum only

Loopback may use plain http. WHEN the client opens TLS, THE SYSTEM SHALL use TLS 1.3 only. THE SYSTEM SHALL offer only `X25519MLKEM768` (IANA `0x11EC`, RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). THE SYSTEM SHALL offer AES-256-GCM and ChaCha20-Poly1305 only. Any TLS connection is post-quantum only. WHEN the server cannot negotiate that group, THE SYSTEM SHALL fail closed. THE SYSTEM SHALL NOT fall back to a classical group.

#### Scenario: Provider

- WHEN the client is built
- THEN `the_provider_offers_only_x25519mlkem768_and_tls_1_3` passes
- AND the key exchange list has one group
- AND that group is `X25519MLKEM768`
- AND each cipher suite is TLS 1.3

### Requirement: Startup stays offline

WHEN the client is created, THE SYSTEM SHALL NOT open a socket.

#### Scenario: Construct

- WHEN `LocalClient::new` runs
- THEN `a_new_client_does_not_open_a_socket` passes
- AND the bound listener accepts no connection
- AND the client SHALL NOT open a socket

### Requirement: HTTPS needs caller roots

WHEN the caller uses https, THE SYSTEM SHALL trust only the PEM roots the caller passed to `with_tls_roots`. WHEN no roots are configured, THE SYSTEM SHALL return `TlsRootsMissing` before it opens a socket.

#### Scenario: Missing roots

- WHEN the base is https
- AND the client has no roots
- THEN `https_without_roots_fails_before_a_socket` passes
- AND the listener accepts no connection

#### Scenario: Loopback handshake

- WHEN the caller supplies the test CA
- AND the server offers only `X25519MLKEM768`
- THEN `a_loopback_tls_handshake_negotiates_x25519mlkem768` passes
- AND the negotiated group is `X25519MLKEM768`
- AND the protocol is TLS 1.3

#### Scenario: Classical group

- WHEN the server offers only X25519
- THEN `a_classical_group_is_rejected` passes
- AND the result is `TlsFailed`

### Requirement: The body cap and the redirect rules

THE SYSTEM SHALL cap a response body at 16 MiB. `with_body_limit` SHALL allow a smaller cap. `with_body_limit` SHALL reject a cap above 16 MiB. WHEN the body is over the cap, THE SYSTEM SHALL return `BodyTooLarge`. THE SYSTEM SHALL NOT run a fallback after `BodyTooLarge`. THE SYSTEM SHALL set `max_redirects` to 0. A 3xx response SHALL be `Unreachable`. THE SYSTEM SHALL set no proxy. THE SYSTEM SHALL ignore proxy environment variables.

#### Scenario: Cap

- WHEN the cap is 4 bytes
- AND the body is longer
- THEN `a_large_body_is_an_error` passes
- AND the result is `BodyTooLarge`
- AND the client calls the server once
- WHEN the cap is above 16 MiB
- THEN `with_body_limit_rejects_a_cap_above_16_mib` passes

#### Scenario: Redirect

- WHEN the server returns 302 to a host that is not loopback
- THEN `a_redirect_off_loopback_fails_closed` passes
- AND the result is `Unreachable`
- AND the client calls the server once

#### Scenario: Proxy

- WHEN `ALL_PROXY` is set during the request
- THEN `the_client_ignores_proxy_env` passes
- AND the loopback server receives the request

## MODIFIED Requirements

## REMOVED Requirements
