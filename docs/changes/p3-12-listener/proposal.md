# Proposal: Loopback listener

## Why

The core needs one loopback socket. Plain HTTP is not enough. The socket must use TLS 1.3 with X25519MLKEM768 only.

## What changes

`meldi-local` listens on `127.0.0.1` only. The listener uses TLS 1.3. The only key exchange is X25519MLKEM768. The only cipher suite is TLS13_AES_256_GCM_SHA384. There is no classical fallback. A bearer token sits inside TLS. The client pins the SHA-384 digest of the server certificate. The certificate encoder is hand-written on aws-lc-rs. Zachary approved Option D on 2026-12-14. rcgen stays a dev-dependency and a test oracle.

## Capabilities

- New: `loopback-listen`: R-NFR-2, R-NFR-4.

## Appetite

One product slice. No new direct Cargo edge.

## No-gos

- No plain HTTP.
- No bind on `::1`, `0.0.0.0`, or a public address.
- No httparse crate. No zeroize crate. No new feature flag.
- No promotion of rcgen to a production dependency.
- No listener in `meldi-core` or `meldi-ui`.
- No browser token delivery.

## Impact

The listener lives in `meldi-local`. Dev Security reviews the socket. This slice does not cite a Dev Security gate file. No path and no sha256 were supplied.
