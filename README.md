# Meldilorn

Meldilorn (short name Meldi) is a modular AI agent harness. The goal is in the [vision](docs/vision/press-release-faq.md) and the [PRD](docs/prd/prd-v0.1.md). Each major part is a module: a model, a router, a tool, a memory store, a workflow step, or a safety rule. A technical user changes a module in code. A non-technical user changes the same parts in the UI. Both edit one saved file. That file is a harness profile. A profile is a versioned set of choices for one job.

`app/meldi-core` checks one read grant and opens one host file. The container tier emits no mount. The same crate stores profiles, memory ports, safety rules, sharing rules, and the workflow graph. `app/meldi-store` keeps one SQLite file per profile. `app/meldi-local` calls a loopback model server. It signs and verifies trust envelopes. It listens on `127.0.0.1` with TLS 1.3.

## Status

This tree is an early build. Design docs and product crates sit together.

**What exists today**

- Design docs, a draft PRD, and accepted ADR-0001 through ADR-0021. The ADR list is in [docs/README.md](docs/README.md).
- Spike code under `spikes/`. Spike S1 is inconclusive: its result file says the Python comparison did not run. Spike S1b records a pass on its probability gate. Spike S3 is a `SandboxPort` sketch. It does not ship an adapter.
- The desktop shell in `app/` (slice P3-0 in the build plan). It is a Tauri 2 shell and a Leptos CSR page. It has one command, `app_version`. Startup names the model, memory, and share constructors. It does not open a model socket. It does not start the loopback listener.
- `app/meldi-core` checks one read grant. The core stores the approval. `apply_read` takes a grant id. It canonicalizes the host file. The canonical path must stay inside the grant directory and must match the approved file. Then it opens that regular file. A directory, a missing file, a symlink that leaves the grant, a symlink inside the grant, a symlink in a parent directory, a hard link, a FIFO, a socket, a device, and a canonical path outside the grant are refused. The port stays uncalled. The container tier returns `NoHandoff` and emits no mount. P3-1 / PR3-3 stays open. The crate does not spawn a runtime and does not open a socket. The profile store saves, diffs, rolls back, and copies a profile. Memory modes are none, session, and long-term. Safety rules are allow, ask, and deny. Sharing and the workflow graph live in this crate.
- `app/meldi-store` opens the SQLite memory file. Files it creates are owner-only.
- `app/meldi-local` sends loopback model requests. `trust.rs` signs and verifies Ed25519 and ML-DSA-65. `listen.rs` is the loopback TLS listener. The bind is `127.0.0.1` only. The only key exchange is X25519MLKEM768. The only cipher suite is TLS13_AES_256_GCM_SHA384.
- Dual license files: [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT).
- `docs/specs/` has no living spec yet.

**What is planned**

The build order is [docs/design/phase3-build-plan.md](docs/design/phase3-build-plan.md). These parts are not product code in this tree:

- MCP tools.
- A product sandbox adapter. Spike S3 does not ship one.
- A localhost browser UI.
- A shell command that starts the loopback listener.
- The P3-13 open-source launch checklist. This plan does not publish crates.

P3-0 is the `app/` shell. P3-1 is the Spike S3 sketch. `meldi-core`, `meldi-local`, and `meldi-store` are in `app/`. The container tier emits no mount.

## Key ideas

The core object is a saved, versioned harness profile. The core has no industry-specific logic. A domain profile is a harness profile for one field or job. Domains live in profiles and modules.

Accepted architecture decisions:

- The core language is Rust (ADR-0003).
- The shape is a microkernel outside and hexagonal inside. A port is a Rust trait (ADR-0006).
- The UI reaches the core only through `UiPort`. The UI is Leptos CSR in a Tauri shell (ADR-0007, ADR-0010).
- A third-party module runs out of process (ADR-0001). It needs a permission manifest. Deny is the default (ADR-0005).
- `SandboxPort` picks the fence. WASM (Wasmtime) is the default. A container (Podman or Docker) is for native code, a GPU, or Python (ADR-0008).
- ADR-0009 says every plug-in load needs a trust verdict. This tree does not wire that load check. The traits are `TrustVerifier` and `TrustSigner`.
- Profile files are strict JSON. Memory is SQLite, one file per profile (ADR-0012).
- The core runs as a localhost service (ADR-0014).
- A profile that uses only local models and local modules must work with no network.

The diagram below is the planned kernel from [docs/design/c4-context-and-containers.md](docs/design/c4-context-and-containers.md). `SandboxPort` in `meldi-core` applies one read-only file plan. This tree also has `LocalModelPort`, `MemoryPort`, `UiPort`, `PolicyPort`, and `TrustVerifier`. The diagram name `TrustPort` is not a trait in this tree.

```mermaid
flowchart TB
  subgraph K["Kernel logic"]
    RUN["Run a profile"]
  end
  RUN --> MP["ModelPort"]
  RUN --> DP["DecisionModelPort"]
  RUN --> TP["ToolPort"]
  RUN --> MEM["MemoryPort"]
  RUN --> UP["UiPort"]
  RUN --> WP["WorkflowEnginePort"]
  RUN --> PP["ProfileStorePort"]
  RUN --> SP["SecretStorePort"]
  RUN --> POL["PolicyPort"]
  RUN --> SB["SandboxPort"]
  RUN --> TR["TrustPort"]
```

Design docs: [docs/design/README.md](docs/design/README.md).

ADR index: [docs/README.md](docs/README.md) and [docs/decisions/](docs/decisions/).

## Repository layout

| Path | What it is |
|---|---|
| `app/` | Product workspace. Crates: `meldi-core`, `meldi-local`, `meldi-store`, `meldi-keystore`, `meldi-sandbox`, `meldi-math`, `meldi-ui`, `meldi-shell`. |
| `docs/` | Vision, PRD, ADRs, design docs, change folders, and an empty `specs/` folder. |
| `spikes/` | Spike experiments. They are not the product. |
| `spikes/s1-laya` | Crate `spike-s1-laya`. Root workspace member. |
| `spikes/s1b-laya-parity` | Parity notes and a container. Not a Cargo workspace member. |
| `spikes/s2-ui` | Crates `spike-s2-screen`, `spike-s2-leptos`, `spike-s2-dioxus`. Root workspace members. |
| `spikes/s2b` | Its own Cargo workspace: `spike-s2b-fixtures`, `spike-s2b-leptos`, `spike-s2b-dioxus`, `spike-s2b-tauri`. The root workspace excludes it. |
| `spikes/s3-sandbox` | Crate `spike-s3-sandbox`. Root workspace member. `spike-s3-guest` is the guest package. |
| `.cargo/` | Cargo config. |
| `.github/workflows/ci.yml` | CI workflow. |
| `Cargo.toml` | Root workspace. It excludes `app/` and `spikes/s2b`. |
| `Cargo.lock` | Root lockfile. |
| `deny.toml` | `cargo deny` config. |
| `book.toml` | mdBook config for a local docs preview. |
| `rust-toolchain.toml` | Rust 1.100.1, with the `wasm32-unknown-unknown` target. |
| `AGENTS.md` | Guide for AI coding agents. |
| `LICENSE-APACHE`, `LICENSE-MIT` | Dual license texts. |

## Getting started

Use Rust 1.100.1. `rust-toolchain.toml` pins that version.

Root workspace:

```sh
cargo build --locked --workspace
cargo test --locked --workspace
```

App scaffold (`app/` is its own workspace):

```sh
cargo build --locked --manifest-path app/Cargo.toml --workspace
cargo test --locked --manifest-path app/Cargo.toml --workspace
```

The default `meldi-shell` build does not link WebKit. The `shell` feature does. CI installs WebKit packages before that feature build. This check did not build `--features shell`.

`spikes/s2b` is a third workspace. This check did not build it.

**Check on this snapshot (2026-12-07)**

Rust was `rustc 1.100.1 (20ddd0171 2026-11-25)`.

On this machine, `c++` is Clang 18. The first `cargo test --locked --workspace` failed while it compiled `esaxx-rs`. Clang did not find `<cstdint>`. It searches for GCC 14 headers. The installed libstdc++ headers are GCC 13. `g++` can compile that include. The same commands were run again with `CC=gcc`, `CXX=g++`, and `CARGO_BUILD_JOBS=2`.

| Command | Result |
|---|---|
| `cargo build --locked --workspace` | Exit 0. |
| `cargo test --locked --workspace` | Exit 0. 37 tests passed. 0 failed. 1 ignored: `tiers_record_each_field` needs `S3_WASMTIME`, `S3_GUEST_WASM`, and `S3_PROBE`. |
| `cargo build --locked --manifest-path app/Cargo.toml --workspace` | Exit 0. |
| `cargo test --locked --manifest-path app/Cargo.toml --workspace` | Exit 0. 9 tests passed (`meldi-shell` 5, `meldi-ui` 4). 0 failed. |

## Security

The core is the trust anchor. Read [docs/design/security-and-sandboxing.md](docs/design/security-and-sandboxing.md).

The core checks every grant against the module manifest and the owner's approval. Then it calls `SandboxPort`. The adapter does not replace those checks. A missing manifest means deny. Third-party modules run outside the core process. WASM (Wasmtime) is the default fence. A container is for native code, a GPU, or Python.

No plug-in load in this tree calls `TrustVerifier`. The traits are `TrustVerifier` and `TrustSigner` in `app/meldi-core/src/trust.rs`. `app/meldi-local/src/trust.rs` signs with Ed25519 and ML-DSA-65. `verify` accepts an envelope only when both signatures match and the SHA-384 digest matches the artifact. A revoked key or a low generation is denied. The shell does not call that check. Spike S3 does not ship an adapter. Known limits are in [SECURITY.md](SECURITY.md).

Report a vulnerability through a GitHub private security advisory: <https://github.com/Springerstine/Meldilorn/security/advisories/new>. Do not open a public issue for a vulnerability. See [SECURITY.md](SECURITY.md).

## Contributing

The owner accepts collaborators. Send each change as a pull request. The owner reviews the pull request. The change workflow is in [docs/README.md](docs/README.md) section 4. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Meldilorn is dual licensed under Apache-2.0 or MIT. SPDX expression: `Apache-2.0 OR MIT`.

- [LICENSE-APACHE](LICENSE-APACHE)
- [LICENSE-MIT](LICENSE-MIT)
