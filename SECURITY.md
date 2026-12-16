# Security

## Model

The core is the trust anchor. The design is in [docs/design/security-and-sandboxing.md](docs/design/security-and-sandboxing.md).

The core checks every grant against the module manifest and the owner's approval. Then it calls `SandboxPort`. The adapter does not replace those checks. A missing manifest means deny.

Third-party modules run outside the core process. The default fence is WASM (Wasmtime). A container (Podman or Docker) is for native code, a GPU, or Python. An OS-level adapter is later. macOS `sandbox-exec` is not a backend.

No plug-in load in this tree calls `TrustVerifier`. The traits are `TrustVerifier` and `TrustSigner` in `app/meldi-core/src/trust.rs`. `app/meldi-local/src/trust.rs` signs with Ed25519 and ML-DSA-65. `verify` accepts an envelope only when both signatures match and the SHA-384 digest matches the artifact. A revoked key or a low generation is denied. The shell does not call that check. Spike S3 sketches `SandboxPort`. It does not ship an adapter.

## Known limits

- One local process can stall the loopback listener. `serve_one` handles one connection at a time. The read deadline is armed once per outer read. A slow byte drip inside that read can hold the listener past the 5 second deadline (P25R2-1).
- Profile files and the SQLite memory file are not encrypted (SPM-9).
- No meldi crate wipes its own secrets. Other crates pull `zeroize` 1.9.2 into the lockfiles. No meldi crate lists it (PR12-3).
- The loopback certificate signature is classical ECDSA P-384 with SHA-384. Owner decision LM-2 is open. It is not accepted.
- Loopback model calls use plain HTTP when the caller base is `http`. `LocalClient::new` has no TLS roots, so an `https` base fails before a socket.

## Report a vulnerability

Report a vulnerability through a GitHub private security advisory:

<https://github.com/Springerstine/Meldilorn/security/advisories/new>

Do not open a public issue for a vulnerability. Do not send secrets, tokens, or key material.
