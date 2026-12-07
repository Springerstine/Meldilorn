# Deployment

- RFC ID: RFC-0008
- Owner: Dev Networking. Reviewers: Dev Security.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0003, ADR-0007, ADR-0008, ADR-0009, ADR-0014, ADR-0015. PRD R-NFR-1 to R-NFR-8, R-OFF-1, R-OFF-2. November Q3, Q8, Q11, Q17, Q20. Phase 3 Q1, Q5, Q20, Q21, Q25.

## 1. Summary

The harness runs on one computer or on a private server. The default listen address is localhost. Offline use is required for local profiles. A container runtime is not required unless a module needs native code, a GPU, or Python.

## 2. Context and problem

PRD G6 and G9 say the product is local and offline-capable. Q8 sets the hardware floor. Q11 keeps the docs site local. The release signature is the root of trust for the built-in verifier (ADR-0009).

## 3. Goals and non-goals

- Goals: one owner machine, a localhost UI, an optional private server, signed releases later, no public bind by default.
- Non-goals: no SaaS (PRD NG1). No paid hosting. No GitHub Pages. No crate publish in this phase (phase 3 Q1). No phone store build.

## 4. Proposed design

### 4.1 Names

The CLI binary is `meldi`. Crate names start with `meldi-`. The desktop app name is Meldilorn. Phase 3 Q1 is a selected option. On 2026-12-05 he answered two cards. One card was at 9:39:53 AM CT. One card was at 9:40:44 AM CT. The 9:40:44 AM CT card wins. Its quote is "Publish when the repo goes public". team-pick status is not recorded in this repo. This phase does not publish crates. Phase 3 Q2 is a selected option (team pick). The name check is a team knockout search (USPTO and the web) for "Meldilorn" and "meldi" in software. No lawyer clearance. The November Q10 line that required legal advice is superseded for this search. The crates.io policy forbids a package that exists only to reserve a name (https://crates.io/policies, source file `svelte/src/routes/policies/+page.svelte` in rust-lang/crates.io). This doc reads Q1 as publishing the real crates at public launch. An empty placeholder would still conflict with that policy. That reading is listed. It is not a second decision.

### 4.2 Targets

| Target | How it runs | Network default |
|---|---|---|
| Desktop | Rust UI in a desktop shell. Tauri is the Q2 choice (https://v2.tauri.app/distribute/). ADR-0010 picks Leptos CSR in that shell. | Localhost only |
| Browser on one computer | The same Rust UI, served on localhost | Localhost only (PRD R-NFR-2) |
| Home server or VPS | Phase 3 Q20 (Zachary, 2026-12-05): the required command starts the core binary on loopback. No container runtime. An optional Compose file may come later. It binds `127.0.0.1` only. | Private address only. No public exposure (PRD NG5). |

ADR-0014 records phase 3 Q5 as a selected option (not the team pick). The card text is "always run the core as a localhost service". Team detail: the desktop UI, the browser UI, and self-host connect through `UiPort`. The default bind is loopback. The socket needs auth. Design that auth with Dev Security before the socket listens. Listen gate: the slice that adds a listener cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation. Spike apps are not this split. P3-0 does not listen. The Tauri plugin note is team detail.

### 4.3 What the user must install

- The core binary, or the desktop bundle that contains it.
- A local model server only if the profile uses Ollama or llama.cpp. The server is outside the core (ADR-0003).
- Wasmtime is inside the core. It is not a separate install (ADR-0008).
- Podman or Docker only for a module that needs native code, a GPU, or Python (Q17, ADR-0008). The UI says so before install.
- On macOS, modules use WASM or a container. The design does not use `sandbox-exec` (Q20).

### 4.4 Hardware

The floor is a CPU-only computer with 16 GB of RAM (PRD R-NFR-3, Q8). A GPU is optional. When a GPU is present, the model server or a GPU module may use it. The core does not require it. Defaults must be chosen so they fit the floor. This doc sets no model-size number.

### 4.5 Offline

- Install of local modules uses local files (PRD R-OFF-2).
- Process start does not open a network connection, check a license server, or check an account server.
- Phase 3 Q25 (Zachary, 2026-12-05): updates are optional and manual. The process does not check for updates at startup. The product does not use the Tauri updater (https://v2.tauri.app/plugin/updater/). An offline machine stays on the installed build.
- A hosted model is marked offline when the network is down (PRD R-OFF-3).

### 4.6 Listen address

The default bind is localhost (PRD R-NFR-2). Phase 3 Q21 is a selected option (not the team pick). The card text is "write an ADR now for one owner-set private address". Team detail follows. The core refuses `0.0.0.0`, `::`, and an empty value. Auth is required. TLS is 1.3 only. `X25519MLKEM768` is required on endpoints we control (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. `X25519MLKEM768` is a key exchange. It cannot sign. The IANA group id is `0x11EC`. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. No vendor overlay. The bind value is an IP literal. The core does not accept a hostname. The core does not do a DNS lookup. It normalizes `::ffff:a.b.c.d` to IPv4 before the range check. It allows loopback, RFC 1918 (https://www.rfc-editor.org/rfc/rfc1918), 169.254.0.0/16, `fc00::/7`, and `fe80::/10` with a scope id. It refuses 100.64.0.0/10, multicast, unspecified addresses, and every public address. A port-forward can expose a private address. Dev Security covers that case in the socket-auth design. The build is later. The slice that adds a listener cites a Dev Security gate file (path and sha256). The slice review checks it.

### 4.7 Releases and trust

The built-in verifier trusts the project key that signs a release (ADR-0009). PROPOSED later work: sign the archive, ship `LICENSE-APACHE` and `LICENSE-MIT`, and document the key id. Do not write the private key into the repo. This phase does not cut a release.

License expression for crates: `Apache-2.0 OR MIT` (https://spdx.org/licenses/).

### 4.8 Docs site

Docs stay on the local computer (Q11). PROPOSED preview command: `mdbook serve`, which serves localhost:3000 by default (https://rust-lang.github.io/mdBook/cli/serve.html). No hosted docs site in this phase.

### 4.9 Rust toolchain for spikes

The spike workspace pins Rust 1.100.1. That is the stable release used to build the spikes (https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/). The pin is the compiler this phase built with. It is not a search for the oldest compiler that still builds. A later raise or drop of the product MSRV goes through a change folder (Q16, PRD R-NFR-8).

### 4.10 Errors

- Bind failure: the process exits and prints the address it tried.
- Missing container runtime: the module does not start. The message names Podman or Docker. Other modules still run.
- Offline hosted step: pause or fallback, as in `agent-runtime-and-models.md`.

## 5. Alternatives considered

- A public default port. Rejected by PRD NG5 and R-NFR-2.
- A required container runtime for every install. ADR-0008 rejected it for modules that can use WASM.
- A phone app. Out of scope (PRD NG3).

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-NFR-1 | A local-only profile runs in a network namespace with no route. |
| R-NFR-2 | The default config bind address is the loopback address. |
| R-NFR-3 | PROPOSED later: run the default local path on a 16 GB CPU-only machine and record the result. This phase does not claim that measurement for the product. Spike notes record only the machine they used. |
| R-NFR-4 | The documented command starts the core binary on loopback (phase 3 Q20). A container runtime is not required. An optional Compose file is later and binds `127.0.0.1` only. If the slice adds a listener, it cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation. |
| R-NFR-8 | `rust-toolchain.toml` and the workspace `rust-version` match the pinned stable compiler. |
| R-OFF-2 | Module install from a local path does not open a socket. UI open does not open an outbound socket. |

## 7. Rollout and migration

The localhost browser UI is in the MVP (PRD R-UI-1, R-UI-4). The desktop app is P1 (PRD R-UI-5). It is not an MVP package. The self-hosted command is P1 (PRD R-NFR-4). Public registry and phone views are later.

## 8. Risks and open questions

- November Q23 is closed. ADR-0010 picks the Tauri shell. Phase 3 Q23 is the profile save conflict. See `profile-model.md`.
- Phase 3 Q1 decides name reservation. This phase does not publish.
- ADR-0014 decides the process split. The core is a localhost service.
- The private bind is specified in ADR-0014. It is not built. No vendor overlay is required.

## 9. Architecture lesson

Ship the trusted core as a local program. Add network only when a profile step asks for it. Extra install steps, such as a container runtime, belong to the modules that need them, not to every user.
