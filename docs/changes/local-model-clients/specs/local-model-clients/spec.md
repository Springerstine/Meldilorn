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

WHEN the host is not `127.0.0.1` or `::1`, THE SYSTEM SHALL fail closed. THE SYSTEM SHALL NOT call that host. THE SYSTEM SHALL parse the URL with `http::Uri`. THE SYSTEM SHALL require a numeric port. THE SYSTEM SHALL reject a query, a fragment, and a backslash.

#### Scenario: Blocked host

- WHEN the base is `http://example.com`
- THEN `only_loopback_hosts_are_allowed` passes
- AND the result is `HostBlocked`
- AND the error text does not contain the host
- WHEN the URL has a query, a fragment, a backslash, or no numeric port
- THEN `loopback_urls_use_http_uri_and_a_numeric_port` passes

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

Loopback may use plain http. WHEN the client opens TLS, THE SYSTEM SHALL use TLS 1.3 only. THE SYSTEM SHALL offer only `X25519MLKEM768` (IANA `0x11EC`, RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). THE SYSTEM SHALL offer `TLS13_AES_256_GCM_SHA384` only. Any TLS connection is post-quantum only. WHEN the server cannot negotiate that group, THE SYSTEM SHALL fail closed. THE SYSTEM SHALL NOT fall back to a classical group.

#### Scenario: Provider

- WHEN the client is built
- THEN `the_provider_offers_only_x25519mlkem768_and_tls_1_3` passes
- AND the key exchange list has one group
- AND that group is `X25519MLKEM768`
- AND the cipher suite list has one suite
- AND that suite is `TLS13_AES_256_GCM_SHA384`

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
- WHEN the PEM is not a certificate
- THEN `a_bad_pem_is_not_a_missing_root` passes
- AND the result is `TlsRootsInvalid`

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
- AND the server accepts one connection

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

### Requirement: Loop depth fails closed

WHEN the caller sets a loop depth, THE SYSTEM SHALL accept only the integers 1 to 8. WHEN the adapter does not support a per-request loop depth, THE SYSTEM SHALL return `ClientError::LoopDepthUnsupported`. THE SYSTEM SHALL NOT open an HTTP request. THE SYSTEM SHALL NOT run the fallback. WHEN `loop_depth` is absent, THE SYSTEM SHALL send the existing JSON body. THE SYSTEM SHALL report `LoopDepthStatus::RuntimeDefault`. WHEN the fallback runs, THE SYSTEM SHALL use the runtime default.

#### Scenario: Bounds and the wire

- WHEN `LoopDepth::new` receives 0
- THEN the result is `None`
- WHEN the value is 1 or 8
- THEN the result is `Some`
- AND `loop_depth_accepts_one_through_eight` passes
- WHEN the value is 9
- THEN the result is `None`
- WHEN `loop_depth` is 4
- AND the adapter does not support a per-request depth
- THEN `a_requested_loop_depth_fails_before_http_and_skips_fallback` passes
- AND the client makes zero HTTP calls
- WHEN `loop_depth` is absent
- THEN `an_unset_loop_depth_keeps_the_runtime_default` passes
- AND the body has no `loop_depth` field
- WHEN a test adapter reports support
- THEN `a_supporting_adapter_reports_the_applied_depth` passes
- AND the status is `Applied`

### Requirement: Old profiles omit loop depth

WHEN a profile or a bundle has no `loop_depth` key, THE SYSTEM SHALL load that model with `loop_depth` absent. WHEN the stored value is 4, THE SYSTEM SHALL round-trip it. WHEN the value is 0, 9, the string `"4"`, the number `4.0`, or an unknown key, THE SYSTEM SHALL reject the file. `schema_version` stays 0. A bundle import still writes no `local-model.json`.

#### Scenario: Codec and bundle

- WHEN the old JSON has no `loop_depth` key
- THEN `loop_depth_loads_from_old_json_and_rejects_bad_values` passes
- AND `bundle_loop_depth_round_trips_and_rejects_bad_values` passes
- AND the pin digest does not change

## MODIFIED Requirements

## REMOVED Requirements
