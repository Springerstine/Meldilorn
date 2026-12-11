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

## MODIFIED Requirements

## REMOVED Requirements
