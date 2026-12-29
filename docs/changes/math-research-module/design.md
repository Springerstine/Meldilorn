# Design: Math research module

ADR-0024 is ACCEPTED. The math module runs out of process in the container tier. JSON-RPC 2.0 stdio is the protocol (ADR-0016). The module holds the proof loop and starts Lean inside its own container. The core routes calls and checks grants. The module never holds a hosted key.

Lean checks use CLI batch first. A fresh batch run gives the final verdict. `lean-toolchain` and the Mathlib commit are pinned in a local digest-pinned image. Check time has no network. The build uses a local Mathlib mirror unless the public host is shown to offer `X25519MLKEM768`.

Proof state lives in a module-owned store behind `ProofStorePort`. The proof log is append-only and hash-chained with SHA-384. `comparator --paranoid` is required for a published or relied-on result.

Local and hosted models are chosen per profile. A hosted call runs the offline gate, then the TLS 1.3 plus `X25519MLKEM768` gate, and fails closed.

Resource limits and loop budgets stay TBD until the measurement spike. The integrator adds the `meldi-math` crate. That crate runs `lake env lean` in the container. The store is files plus SQLite. This wave obtained no Lean pin.

Wave 0 holds every `lib.rs`, `demo.rs`, `Cargo.toml`, and `Cargo.lock` for the later integrator, except the minimum `lib.rs` module declarations that make this freeze compile.

PR 53 carryovers DA-P53-17, DA-P53-18, DA-P53-11, DA-P53-3, DA-P53-19, and DA-P53-20 go to the first later worker. Wave 0 does not implement them.
