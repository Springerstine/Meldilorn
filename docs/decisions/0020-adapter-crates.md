# ADR-0020: Adapter crates for the model client and the file store

- Status: ACCEPTED (2026-12-11)
- Date: 2026-12-11
- Owner: Dev Architect. Reviewers: Dev Security, Dev Design.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0006, ADR-0012, ADR-0013. R-UI-4.
- Zachary approved Option B on 2026-12-11 at 08:53 CT. The approval is an owner chat decision.

## Context and problem

`meldi-core` held the ureq model client and the SQLite memory store. The page must not pull those crates (R-UI-4). The core should stay domain types and ports.

## Decision drivers

- The page depends on the core only for `UiPort` and the types that port needs.
- The model client keeps TLS 1.3, `X25519MLKEM768`, and `TLS13_AES_256_GCM_SHA384` only.
- The file store stays SQLite, one file per profile (ADR-0012).
- Host file helpers stay off the page crate.

## Options

### Option A: Keep the clients inside `meldi-core`

**Plain summary:** ureq, rustls, and rusqlite stay direct dependencies of the core.
- Pros: One crate. No move.
- Cons: The page build pulls the model client and the file store. Host file helpers sit on the same public surface.

### Option B: Workspace adapter crates

**Plain summary:** `meldi-local` owns the model client. `meldi-store` owns the SQLite file store. `meldi-core` keeps the domain and the ports. The shell is the composition root.
- Pros: The page cannot depend on ureq or rusqlite unless someone adds that dependency. Each adapter can change without a page rebuild of those crates. The boundary matches ADR-0006.
- Cons: More crates. The shell must wire the adapters. Host file checks for memory live in the store, and the core keeps its own copy for profiles and staging.

### Option C: One adapter crate for both clients

**Plain summary:** One `meldi-adapters` crate depends on ureq and rusqlite.
- Pros: One extra crate.
- Cons: A memory change rebuilds the model client. The page could still take both by depending on that one crate.

## Decision outcome

**Option B.**

Zachary approved Option B on 2026-12-11 at 08:53 CT. The approval is an owner chat decision. `meldi-core` is pure domain plus ports. `meldi-local` and `meldi-store` are the adapters. The shell wires them. The page does not.

`owner_fs` stays private to `meldi-core`. The memory file helpers live in `meldi-store`. The page cannot call them.

## Adapter crate list

- `meldi-local`: model client and trust verifier.
- `meldi-store`: SQLite file store.
- `meldi-keystore`: OS password store.
- `meldi-sandbox`: Podman and Docker adapters. Zachary lifted the hold on DA-P53-1 on 2026-12-29. Process spawn, argv builders, and runtime state live in this crate. `meldi-core` keeps `SandboxPort`, the domain types, the permission and approval gate, and the module host.

## Consequences

- Good: R-UI-4 can fail a test when the resolved lock graph of the page names the model client or the file store. The test reads `app/Cargo.lock`, not only the page manifest.
- Good: TLS and SQLite stay out of the domain crate.
- Bad: The store and the core each have host file checks. A change to those checks must be made in both places.

## Architecture lesson

Put the HTTP client and the database behind ports. Let the shell build them. Do not export host file helpers to the page.

## Amendment

2026-12-29. Approval source: Zachary, Dec 29, 2026 5:45 AM ET, in Dev Tech Lead chat. This note records the owner approval for the DA-P53-1 adapter move. The accepted text above stays.
