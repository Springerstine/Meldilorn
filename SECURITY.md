# Security

## Model

The core is the trust anchor. The design is in [docs/design/security-and-sandboxing.md](docs/design/security-and-sandboxing.md).

The core checks every plug-in with `TrustPort` before load. It checks every grant against the module manifest and the owner's approval. Then it calls `SandboxPort`. The adapter does not replace those checks. A missing manifest means deny.

Third-party modules run outside the core process. The default fence is WASM (Wasmtime). A container (Podman or Docker) is for native code, a GPU, or Python. An OS-level adapter is later. macOS `sandbox-exec` is not a backend.

The product verifier and the product sandbox adapters are planned. They are not product code in this tree. Spike S3 sketches `SandboxPort`. It does not ship an adapter.

ADR-0015 accepts hybrid signatures. Each plug-in hash and each manifest hash carries an Ed25519 signature and an ML-DSA-65 signature. Both must verify. The envelope design is open. That open item blocks signing code.

## Report a vulnerability

Report a vulnerability through a GitHub private security advisory:

<https://github.com/Springerstine/Meldilorn/security/advisories/new>

Do not open a public issue for a vulnerability. Do not send secrets, tokens, or key material.
