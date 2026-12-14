# Spec Delta: loopback-listen

## Purpose

One loopback TLS listener serves the local owner. Plain HTTP is out. The listener is not in `meldi-core` or `meldi-ui`.

## ADDED Requirements

### Requirement: TLS 1.3 with one post-quantum group

WHEN the listener accepts a connection, THE SYSTEM SHALL use TLS 1.3 only AND SHALL offer only X25519MLKEM768 AND SHALL offer only TLS13_AES_256_GCM_SHA384. WHEN a client offers only a classical group, THE SYSTEM SHALL fail the handshake.

#### Scenario: Handshake

- WHEN the pin matches
- THEN `a_pinned_handshake_reaches_health_and_a_wrong_pin_fails` passes
- AND `a_classical_client_fails_the_handshake` passes

### Requirement: Bind is 127.0.0.1 only

WHEN a bind address is not the string `127.0.0.1` or the port is below 1024, THE SYSTEM SHALL refuse it. WHEN the peer is not 127.0.0.1, THE SYSTEM SHALL refuse it. WHEN bind fails, THE SYSTEM SHALL write `listen-deny-bind`, delete the token file, and not retry.

#### Scenario: Address

- WHEN the address list includes empty, `0.0.0.0`, `::`, `::1`, `localhost`, `127.0.0.2`, and a private address
- THEN `bind_accepts_only_localhost_and_a_high_port` passes
- AND `a_failed_bind_unlinks_the_token_and_audits` passes
- AND `the_connection_cap_is_sixteen` passes

### Requirement: The certificate is fixed and pinned

WHEN the listener starts, THE SYSTEM SHALL mint one v3 certificate with a random positive serial, the common name `127.0.0.1`, a short validity, SAN IP 127.0.0.1, CA=false, digitalSignature, and serverAuth. THE SYSTEM SHALL sign it with ECDSA P-384 and SHA-384. That signature is carry LM-2. WHEN the client pin is not the SHA-384 digest of that DER, THE SYSTEM SHALL fail closed.

#### Scenario: Certificate

- WHEN rustls loads the DER
- THEN `many_certificates_encode` passes
- AND `the_fields_match_the_rcgen_oracle` passes
- AND `length_encoding_covers_the_boundaries` passes
- AND `serial_handles_the_high_bit_and_leading_zeros` passes

### Requirement: HTTP checks fail closed

WHEN a request arrives, THE SYSTEM SHALL check Host, then Origin, then Sec-Fetch-Site, then the bearer token, then the route. WHEN any check fails, THE SYSTEM SHALL deny the request, including `/health`. WHEN the header block, the header count, or the body cap is exceeded, THE SYSTEM SHALL return 400. WHEN a header line has whitespace before the colon, starts with a space or a tab, uses a non-token name, or puts a control byte in a value, THE SYSTEM SHALL return 400. WHEN the handshake and the header read together pass one deadline, THE SYSTEM SHALL stop that connection. WHEN the audit append fails, THE SYSTEM SHALL stop the listener. A peer deny uses `listen-deny-peer`. A full cap uses `listen-deny-cap`.

#### Scenario: HTTP

- WHEN the token is missing or wrong
- THEN `health_without_a_token_is_denied` passes
- AND `http_checks_fail_closed_in_order` passes
- AND `an_audit_failure_stops_the_listener` passes

## MODIFIED Requirements

## REMOVED Requirements

## Test map

| Id | Check | Test |
| --- | --- | --- |
| T1 | Bind string `127.0.0.1` only | `bind_accepts_only_localhost_and_a_high_port` |
| T2 | Port 1024 to 65535 | `bind_accepts_only_localhost_and_a_high_port` |
| T3 | Peer is 127.0.0.1 | `the_connection_cap_is_sixteen` |
| T4 | 16 connections | `the_connection_cap_is_sixteen` |
| T5 | 8 KiB headers | `http_checks_fail_closed_in_order` |
| T6 | 32 headers | `http_checks_fail_closed_in_order` |
| T7 | 64 KiB body | `http_checks_fail_closed_in_order` |
| T8 | No Transfer-Encoding | `http_checks_fail_closed_in_order` |
| T9 | No Upgrade or WebSocket | `http_checks_fail_closed_in_order` |
| T10 | GET and POST only | `http_checks_fail_closed_in_order` |
| T11 | `/health` needs the token | `health_without_a_token_is_denied` |
| T12 | Bearer compare | `a_pinned_handshake_reaches_health_and_a_wrong_pin_fails` |
| T13 | Host | `http_checks_fail_closed_in_order` |
| T14 | Origin | `http_checks_fail_closed_in_order` |
| T15 | Sec-Fetch-Site | `http_checks_fail_closed_in_order` |
| T16 | Audit labels, file mode 0600, stop on audit failure | `a_failed_bind_unlinks_the_token_and_audits`, `an_audit_failure_stops_the_listener`, `a_pinned_handshake_reaches_health_and_a_wrong_pin_fails` |
| C1 | rustls accepts the DER | `many_certificates_encode` |
| C2 | PQ handshake, wrong pin, classical client | `a_pinned_handshake_reaches_health_and_a_wrong_pin_fails`, `a_classical_client_fails_the_handshake` |
| C3 | rcgen field oracle | `the_fields_match_the_rcgen_oracle` |
| C4 | Lengths 127, 128, 255, 256, 65535, 65536 | `length_encoding_covers_the_boundaries` |
| C5 | Serial high bit and leading zeros | `serial_handles_the_high_bit_and_leading_zeros` |
| C6 | Many certificates verify | `many_certificates_encode` |
