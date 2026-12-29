# Design: Module host and container sandbox

The container adapters live in `meldi-sandbox` behind `SandboxPort`. ADR-0020 names this crate. `meldi-core` keeps the port, the domain types, the permission and approval gate, and the module host. The shell wires the adapters. The page does not.

Scratch lives under one Meldilorn-owned root, per profile and module. The core canonicalizes that path once. The adapter mounts only that canonical path.

A session handle starts one module, runs more than one call, and stops the module on drop or on close. Module-to-host request routing is the math-module wave's next seam. This wave does not add that routing.

Both Podman and Docker ship, as ADR-0008 writes. The image is local and pinned by digest. Argv uses `--pull=never`. Isolation flags reuse the S3 record: `--read-only`, `--cap-drop=ALL`, `--network=none` unless the profile grants network and offline-only is off, one writable `/scratch` volume, `--memory=128m`, `--pids-limit=32`, `--cpus=1`, and a 30 second host kill. The adapter uses the runtime default seccomp profile. The adapter does not mount the host home.

JSON-RPC 2.0 uses newline-delimited JSON. One object occupies one line. The line cap is 4096 bytes.

Windows and macOS roots use `rustls-native-certs` 0.8.5. Project crates keep `#![forbid(unsafe_code)]`. Linux keeps the three PEM paths. TLS stays TLS 1.3 plus `X25519MLKEM768`.

`secret-service` 5.2.0 and 6.0.0 both stay. `keyring` 4.2.0 still pulls 5.2.0.
