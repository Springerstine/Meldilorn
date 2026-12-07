# ADR-0005: Third-party module sandboxing

- Status: ACCEPTED (2026-11-29); AMENDED BY ADR-0008 (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Format: MADR (https://adr.github.io/madr/)
- **Amended by ADR-0008 (ACCEPTED 2026-11-29):** The permission list (manifest) and deny-by-default rule stay. The "one container per third-party module" rule is replaced by tiered adapters behind `SandboxPort`: WASM (Wasmtime) by default, container (Podman or Docker) when native code, GPU, or Python is needed, OS-level later. The core enforces the permission list for every adapter. See `0008-sandbox-backends.md`.
- **Zachary's pick: Option D, permission list (manifest) + one container per third-party module (as recommended).** Picked Nov 29, 2026, 8:27 AM CT.

## Context and problem

When the project is open source, users will install modules written by others. A module can be buggy or hostile. It could read files, send data out, or take secrets. PRD R-SAFE-3 and R-SAFE-6 need a permission check and a sandbox. We must decide how to isolate third-party modules.

## Decision drivers

- Deny by default: a module gets only the permissions it declares and the user grants.
- Works on a laptop and on a self-hosted server.
- Low setup for non-technical users.
- Fits ADR-0001 (out-of-process third-party modules, if picked).

## Options

### Option A: One container per module
**Plain summary:** Each third-party module runs in its own container (for example Docker) with only the folders, network, and secrets it declared.
- Pros: Strong isolation with known tools. Same on Linux, macOS, and Windows when Docker is present. Network can be off by default.
- Cons: Heavy on a laptop (memory, start time). Needs Docker or a similar runtime installed.

### Option B: OS-level sandbox with a permission manifest
**Plain summary:** The module runs as a normal process, but inside an OS sandbox (for example bubblewrap or gVisor on Linux) that enforces its manifest. [UNVERIFIED: tool behavior and macOS/Windows options not researched.]
- Pros: Lighter than containers. Fine-grained file and network rules.
- Cons: Linux-first. Different tools per OS. More work to get right.

### Option C: Trust tiers only, no sandbox
**Plain summary:** Mark modules as "built-in", "signed", or "community". Warn on community modules, but run them normally.
- Pros: Easiest to build. No extra runtime.
- Cons: Weak. One bad module can take secrets or files. A warning is not a control.

### Option D: Trust tiers + permission manifest + container by default
**Plain summary:** Every module has a manifest (files, network, shell, secrets). Built-in signed modules can run in-process. All other modules run in a container that enforces the manifest. The user sees and grants permissions at install. An OS-level sandbox (Option B) can be added later as a lighter path.
- Pros: Strong default. Clear to users. Room to get lighter later.
- Cons: Container cost for each third-party module. Must keep manifests and container rules in sync.

## Recommendation

**Option D.** Deny by default, enforced by a container, with trust tiers for the UI and the permission manifest as the single statement of need. Prompt-injection rules also apply: tool output is data, never instructions (PRD R-TOOL-3). Dev Security reviews all exposure and permission changes. [OUR ANALYSIS]

## Consequences (D picked)
- Good: A bad module is limited to what the user granted.
- Bad: Docker (or a similar runtime) becomes a dependency for third-party modules.
- Follow-up: Threat model (STRIDE), manifest schema, and signing in `../design/security-and-sandboxing.md`.

## Architecture lesson

**Least privilege:** give each part only the access it needs, and make it ask for that access in writing (the manifest). Then **enforce** the written list with a real barrier (the sandbox). A label or a warning is information; a sandbox is a control. Good security uses both.

## Zachary's pick (2026-11-29)

**Pick:** Option D, permission list (manifest) + one container per third-party module (as recommended).

**Pros:**
- Deny by default: a module gets only what it declares and the user grants.
- The container enforces the list; it is a real barrier, not a warning.
- Works the same on any OS with a container runtime. From Rust, the core can drive Docker through its API (crate `bollard`, https://github.com/fussybeaver/bollard) [UNVERIFIED: fit not tested].

**Cons:**
- Each third-party module costs memory and start time.
- Docker or a similar runtime becomes a dependency for third-party modules.
- Manifest and container rules must stay in sync.

**Architecture lesson (to explain to an employer):**
> I applied least privilege. Every module states in writing what it needs: files, network, secrets. The user grants that list, and a container enforces it. A trust label tells the user something; a sandbox actually stops the module. Good security design uses both.
