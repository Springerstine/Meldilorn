# Meldilorn

Meldilorn (short name Meldi) is a modular AI agent harness. The goal is in the [vision](docs/vision/press-release-faq.md) and the [PRD](docs/prd/prd-v0.1.md). Each major part is a module: a model, a router, a tool, a memory store, a workflow step, or a safety rule. A technical user changes a module in code. A non-technical user changes the same parts in the UI. Both edit one saved file. That file is a harness profile. A profile is a versioned set of choices for one job. The product core that does this work is planned. `app/meldi-core` checks one read grant and opens one host file. The container volume uses the checked fd. The rest of the kernel is not in this tree yet.

## Status

This tree is in the design phase, with an early build. `app/meldi-core` checks one read grant. The rest of the product core is not built.

**What exists today**

- Design docs, a draft PRD, and accepted ADR-0001 through ADR-0018. The ADR list is in [docs/README.md](docs/README.md).
- Spike code under `spikes/`. Spike S1 is inconclusive: its result file says the Python comparison did not run. Spike S1b records a pass on its probability gate. Spike S3 is a `SandboxPort` sketch. It does not ship an adapter.
- The desktop shell scaffold in `app/` (slice P3-0 in the build plan). It is a Tauri 2 shell and a Leptos CSR page. It has one command, `app_version`. It has no product feature. Kernel crates are not in that slice.
- `app/meldi-core` checks one read grant. The core stores the approval. `apply_read` takes a grant id. It canonicalizes the host file. The canonical path must stay inside the grant directory and must match the approved file. Then it opens that regular file. A directory, a missing file, a symlink that leaves the grant, a symlink inside the grant, a symlink in a parent directory, a hard link, a FIFO, a socket, a device, and a canonical path outside the grant are refused. The port stays uncalled. The container volume source is the checked fd, for example `/proc/self/fd/N`. The same call re-checks that path. The crate does not spawn a runtime and does not open a socket.
- Dual license files: [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT).
- `docs/specs/` has no living spec yet.

**What is planned**

The build order is [docs/design/phase3-build-plan.md](docs/design/phase3-build-plan.md). These slices are not product code in this tree:

- P3-2 profile store (save, diff, rollback, and copy).
- P3-3 memory modes (none, session, and long-term). The planned store is SQLite, one file per profile.
- P3-4 safety rules (allow, ask, and deny) and the audit log.
- P3-5 local model clients for Ollama and llama.cpp.
- P3-6 simple mode UI through `UiPort`.
- P3-7 built-in trust verifier.
- P3-8 and P3-9 profile sharing rules.
- P3-10 workflow graph and diff.
- P3-11 other P1 work: MCP tools, module pinning, export and import, starter templates, product sandbox adapters, and the localhost browser UI.
- P3-12 self-host command. The planned command starts the core binary on loopback.
- P3-13 open-source launch checklist. This plan does not publish crates.

P3-0 is the `app/` scaffold. P3-1 is the Spike S3 sketch. `meldi-core` is in `app/`. It checks one read grant and opens one host file. The container volume uses the checked fd. The other kernel crates are not in this tree.

## Key ideas

The core object is a saved, versioned harness profile. The core has no industry-specific logic. A domain profile is a harness profile for one field or job. Domains live in profiles and modules.

Accepted architecture decisions:

- The core language is Rust (ADR-0003).
- The shape is a microkernel outside and hexagonal inside. A port is a Rust trait (ADR-0006).
- The UI reaches the core only through `UiPort`. The UI is Leptos CSR in a Tauri shell (ADR-0007, ADR-0010).
- A third-party module runs out of process (ADR-0001). It needs a permission manifest. Deny is the default (ADR-0005).
- `SandboxPort` picks the fence. WASM (Wasmtime) is the default. A container (Podman or Docker) is for native code, a GPU, or Python (ADR-0008).
- Every plug-in load needs a `TrustPort` verdict (ADR-0009).
- Profile files are strict JSON. Memory is SQLite, one file per profile (ADR-0012).
- The core runs as a localhost service (ADR-0014).
- A profile that uses only local models and local modules must work with no network.

The diagram below is the planned kernel from [docs/design/c4-context-and-containers.md](docs/design/c4-context-and-containers.md). `SandboxPort` in `meldi-core` applies one read-only file plan. The other ports are not product code in this tree yet.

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
| `app/` | Product workspace. Crates: `meldi-ui`, `meldi-shell`, `meldi-core`. `meldi-core` checks one read grant and opens one host file. |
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

The core checks every plug-in with `TrustPort` before load. It checks every grant against the module manifest and the owner's approval. Then it calls `SandboxPort`. The adapter does not replace those checks. A missing manifest means deny. Third-party modules run outside the core process. WASM (Wasmtime) is the default fence. A container is for native code, a GPU, or Python.

The product verifier and the product adapters are planned. Spike S3 does not ship an adapter. ADR-0015 accepts hybrid Ed25519 and ML-DSA-65 signatures. Both must verify. The envelope design is open. That open item blocks signing code.

Report a vulnerability through a GitHub private security advisory: <https://github.com/Springerstine/Meldilorn/security/advisories/new>. Do not open a public issue for a vulnerability. See [SECURITY.md](SECURITY.md).

## Contributing

The owner accepts collaborators. Send each change as a pull request. The owner reviews the pull request. The change workflow is in [docs/README.md](docs/README.md) section 4. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Meldilorn is dual licensed under Apache-2.0 or MIT. SPDX expression: `Apache-2.0 OR MIT`.

- [LICENSE-APACHE](LICENSE-APACHE)
- [LICENSE-MIT](LICENSE-MIT)
