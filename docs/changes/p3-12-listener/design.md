# Design: Loopback listener

## Module

The listener is `meldi-local::listen`. The certificate encoder is `meldi-local::tls::cert_der`. `meldi-core` stores one audit row. It does not open a socket. `meldi-ui` does not link the listener.

## TLS

The server uses the rustls provider that `meldi-local` already builds. Protocol version is TLS 1.3 only. Key exchange is X25519MLKEM768 only. Cipher suite is TLS13_AES_256_GCM_SHA384 only. A client that offers only X25519 fails the handshake.

## Certificate

The encoder writes one fixed X.509 v3 certificate. The subject and the issuer use the common name `127.0.0.1`. The SAN is the IP `127.0.0.1` only. basicConstraints sets CA to false. keyUsage is digitalSignature. extendedKeyUsage is serverAuth. The serial is a random positive integer of at most 20 content bytes. The validity is short. The signature is ECDSA P-384 with SHA-384 through aws-lc-rs. That classical signature is carry LM-2. The client pin covers it. Zachary approved Option D on 2026-12-14. The private key stays in process memory. Debug redacts it. Drop overwrites the PKCS#8 bytes. The key is not logged and is not written to disk.

DER length uses the short form under 128 bytes and the long form at 128 bytes and above. Arithmetic is checked. The encoder returns an error. It does not panic on input.

## Pin

The client computes SHA-384 over the exact certificate DER. The listener writes that digest to `listen-cert.sha384` next to the token file. Mode is 0600. A mismatch fails closed.

## HTTP

The parser is hand-written on `std`. It accepts HTTP/1.1 GET and POST. The check order is Host, Origin, Sec-Fetch-Site, the bearer token, then the method and the route. Host must be `127.0.0.1:<port>`. Origin is absent or exactly `https://127.0.0.1:<port>`. Sec-Fetch-Site is absent, `same-origin`, or `none`. The bearer token is 32 random bytes, stored as 64 lowercase hex. Compare uses `aws_lc_rs::constant_time::verify_slices_are_equal`. `/health` still requires the token.

Caps: 16 connections, 8 KiB of headers, 32 headers, 64 KiB body, 5 second read timeout. Transfer-Encoding, Upgrade, and WebSocket are refused. There is no CORS header. The response sets `Cache-Control: no-store`.

## Files and audit

The token file is `<owner dir>/listen-token`. The writer is the existing private-file helper. The directory mode is 0700. The file mode is 0600. Create is exclusive and does not follow a link. The files are written before bind. A failed bind deletes them. Drop deletes them. A deny writes one audit row. The labels are `listen-deny-bind`, `listen-deny-host`, `listen-deny-origin`, and `listen-deny-auth`. A Sec-Fetch-Site failure uses `listen-deny-origin`. A method, header, or route failure after the token uses `listen-deny-auth`. The row holds no request bytes. A failed audit append closes the connection and stops the listener.

## Gate

ADR-0014 asks for a Dev Security gate file with a path and a sha256. This slice does not have that file. The gap is recorded in the ADR note. It is not filled with a made-up digest.
