# ADR-0013: One product workspace

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev Architect. Reviewers: Dev Design, Dev Security.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0003, ADR-0006, ADR-0010. Phase 3 Q4. `../design/module-architecture.md`. `../design/phase3-build-plan.md`.
- **Selected option (team pick):** grow `app/` into the one product workspace. One lockfile. `meldi-core` comes first. Kernel crates take no Tauri dependency. Spikes stay apart. Picked 2026-12-05.

## Context and problem

The desktop scaffold lives in `app/`. Spike crates stay outside that workspace. `module-architecture.md` required an ADR before product kernel crates exist. The open choice was a new workspace, or growth of `app/`.

## Decision drivers

- One lockfile for the product.
- The kernel must build without the desktop shell.
- Spikes stay time-boxed. They do not join the product graph.
- Crate names start with `meldi-`. The names are reserved at public launch (phase 3 Q1), not in this ADR's build.

## Options

### Option A: Grow `app/` into the product workspace

**Plain summary:** The product crates join the `app/` workspace. One `Cargo.lock` covers them. The first new crate is `meldi-core`. Kernel crates do not depend on Tauri.
- Pros: One product graph. The shell and the core share one lock. A kernel test does not link the webview. Spikes stay on their own workspace.
- Cons: `app/` started as a shell. Its name is easy to misread as UI-only. The workspace must keep the kernel free of Tauri features.

### Option B: A new workspace beside `app/`

**Plain summary:** Product crates live in a second workspace. `app/` stays the shell.
- Pros: The shell folder stays small. The kernel has a clean root.
- Cons: Two lockfiles. Version drift between the shell and the core. The UI already reaches the core only through `UiPort`. A second workspace does not make that boundary stronger.

### Option C: Put spikes and the product in one workspace

**Plain summary:** Spike crates join the product lockfile.
- Pros: One `cargo test` for everything.
- Cons: Spike pins and product pins fight. A spike failure blocks the product. The spike rule is a short time box and a written result.

## Decision outcome

**Option A.**

Grow `app/` into the one product workspace. One lockfile. Add `meldi-core` first. Kernel crates take no Tauri dependency. Spikes stay apart. This ADR does not add the crates. A later slice adds them.

## Consequences

- Good: The product has one lock when the kernel slice starts.
- Good: The shell can change without a kernel rebuild that pulls Tauri into the core.
- Bad: Readers must learn that `app/` holds more than the window.
- The P3-0 scaffold stays a window. It does not gain kernel crates in that slice.

## Architecture lesson

Keep experiments off the product lockfile. Let the kernel compile with no UI toolkit. One workspace is enough when the port, not the folder, is the boundary.

## Selected option (team pick), 2026-12-05

**Pick:** Phase 3 Q4. Grow `app/` into the one product workspace. One lock. `meldi-core` first. Kernel crates take no Tauri dependency. Spikes stay apart.

**Pros:**
- One product lockfile.
- The kernel does not depend on Tauri.
- Spikes cannot move product pins.

**Cons:**
- The `app/` path now means the product, not only the shell.
- The crates are still not in the tree. This ADR only allows them.

**Architecture lesson (to explain to an employer):**
> I put the product in one workspace and left the spikes out. The core crate comes first and does not link the desktop shell. The UI still crosses `UiPort`. The folder is not the architecture boundary.
