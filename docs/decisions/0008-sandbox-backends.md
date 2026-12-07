# ADR-0008: Sandbox backends (amends ADR-0005)

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking, Dev AI Harness.
- Format: MADR (https://adr.github.io/madr/)
- Amends: ADR-0005 (permission list + one container per third-party module). If accepted, the permission list stays; the "container for every module" rule becomes "the right backend for each module, behind one port".
- Related: open question Q17 (is a container runtime acceptable as a required dependency?). Zachary asked for an explanation; this ADR is that explanation.
- **Zachary's pick: Tiered, swappable sandbox plug-in behind `SandboxPort` (as recommended, with additions).** Picked Nov 29, 2026, 8:42 AM CT. Resolves Q17 and Q18.
- Source check date for all links and repo facts: Nov 29, 2026.

## Context and problem (plain words)

A **sandbox** is a fence around a module. The module can only touch what the fence allows: some folders, maybe the network, maybe one secret. ADR-0005 picked a container as the fence for every third-party module. That is strong, but it has a cost: the user must install a container runtime (for example Docker), each container uses memory, and on a Mac a Linux container runs inside a hidden Linux virtual machine.

Q17 asks: is that cost OK for everyone? The answer depends on the module. A small text tool does not need a whole container. A Python model with a GPU does. So this ADR asks: **which fences do we support, and which one is the default?**

The permission list (manifest) from ADR-0005 does not change. Only the backend that enforces it changes.

## Decision drivers
- Deny by default. The backend must really enforce the manifest.
- Low install friction for non-technical users (ideally nothing extra to install).
- Works on Linux, macOS, and Windows, or degrades in a clear and safe way.
- Supports modules that need native code, a GPU, or Python (the Laya fallback in ADR-0003).
- Fits the Rust core (ADR-0003) and the `SandboxPort` (ADR-0006).

## Options

### Option A: Containers (Docker, Podman, youki)
**Plain summary:** Each module runs in its own Linux container, with only the folders, network, and secrets it declared.
- Tools: Docker; Podman (daemonless, Apache-2.0: https://podman.io/ ; https://github.com/containers/podman); youki (an OCI container runtime written in Rust, Apache-2.0: https://github.com/youki-dev/youki). The Rust core can drive Docker's API with crate `bollard` (https://github.com/fussybeaver/bollard).
- Pros: Strong, well-known isolation. Runs any language, native code, and Python. GPU pass-through is possible [UNVERIFIED for our setup]. Same image on every host.
- Cons: Needs a container runtime installed (this is Q17). Memory and start-up cost per module. On macOS and Windows, Linux containers run inside a Linux VM: Docker Desktop for Mac (https://docs.docker.com/desktop/setup/install/mac-install/) and Apple's `container` tool, which "create[s] and run[s] Linux containers as lightweight virtual machines" and needs Apple silicon (https://github.com/apple/container). Containers share the host kernel on Linux, so a kernel bug can break the fence.

### Option B: WebAssembly (Wasmtime component model, Extism)
**Plain summary:** The module is compiled to WebAssembly (WASM). It runs inside the Rust core's WASM runtime. By default it can touch nothing; the host grants each capability (a folder, an HTTP call) by hand.
- Tools: Wasmtime (Rust, Apache-2.0: https://github.com/bytecodealliance/wasmtime ; https://docs.wasmtime.dev/); the WebAssembly Component Model gives typed interfaces between host and module (https://component-model.bytecodealliance.org/); Extism, a plug-in framework on top of WASM built for running "arbitrary, untrusted code" in plug-in systems (BSD-3-Clause: https://github.com/extism/extism ; https://extism.org/docs/overview).
- Pros: Nothing extra to install; the runtime is a Rust library inside the core. Very fast start. Same behavior on Linux, macOS, and Windows. Capability-based: deny by default is the natural state. Typed interfaces map well to our Rust ports.
- Cons: Modules must compile to WASM. Many Python and native libraries do not [UNVERIFIED: per-library]. No general GPU access (see GPU note). Thread and socket support depend on WASI versions [UNVERIFIED: not checked in detail].
- **GPU note (verified in part):** Wasmtime's `wasi-nn` support can run ML inference on a GPU through the host. ONNX Runtime with NVIDIA CUDA was added in Wasmtime 42.0.0 (release notes: https://github.com/bytecodealliance/wasmtime/releases/tag/v42.0.0 ; PR: https://github.com/bytecodealliance/wasmtime/pull/12044). The example README says GPU "only supports Nvidia CUDA ... for now" and that ONNX Runtime "will silently fall back" to CPU if CUDA is missing (https://github.com/bytecodealliance/wasmtime/blob/main/crates/wasi-nn/examples/classification-component-onnx/README.md). The OpenVINO backend maps a GPU target too (https://docs.rs/wasmtime-wasi-nn/latest/wasmtime_wasi_nn/wit/enum.ExecutionTarget.html). General GPU compute (`wasi:webgpu`, from the wasi-gfx work) is only a **Phase 2 proposal** (https://github.com/WebAssembly/wasi-gfx). The wasi-nn proposal repo's last push was Oct 2024 (GitHub API) [needs re-check of its phase]. **Summary: WASM GPU = inference through wasi-nn on NVIDIA CUDA (and OpenVINO), not general GPU, and not Apple GPUs [UNVERIFIED: no Metal backend found].**

### Option C: OS-level sandboxing (Landlock + seccomp, bubblewrap, nsjail; macOS limits)
**Plain summary:** The module runs as a normal process. The operating system's own security features limit what it can do. No container image.
- Linux tools: Landlock limits file access for unprivileged processes (kernel docs: https://docs.kernel.org/userspace-api/landlock.html; Rust crate: https://github.com/landlock-lsm/rust-landlock); seccomp limits system calls (https://docs.kernel.org/userspace-api/seccomp_filter.html); bubblewrap, the "unprivileged sandboxing tool used by Flatpak" (https://github.com/containers/bubblewrap); nsjail uses "Linux namespaces, cgroups, rlimits and seccomp-bpf" (Apache-2.0: https://github.com/google/nsjail).
- **macOS status (verified in part):** macOS has Seatbelt. Its `sandbox-exec` tool prints "WARNING: sandbox-exec is deprecated. Consider adopting the App Sandbox instead." (quoted in an open issue on Apple's containerization repo: https://github.com/apple/containerization/issues/737). That issue says no published replacement covers CLI/server process sandboxing; App Sandbox needs signed entitlements and an Xcode project. The `sandbox-exec` man page shows "(DEPRECATED)" (https://github.com/openai/codex/issues/215). Third-party research says it still works on macOS 26 and that agent tools such as Codex CLI and Claude Code use it (https://github.com/acumenix/hazmat-sandbox-withrules/blob/master/docs/research/macos-sandboxing-internals.md) [third-party; not Apple]. Microsoft's MXC applies Seatbelt with `sandbox_init()` and lists limits: no allow/deny by hostname, IP, or port; outbound network is on or off (https://github.com/microsoft/mxc/blob/main/docs/backends/seatbelt/seatbelt-backend.md). **Summary: macOS OS-level sandboxing works today but is deprecated, coarse on network rules, and has no Apple-supported replacement for this use.**
- Windows: not researched [UNVERIFIED].
- Pros: No container runtime. Low overhead. Native code, Python, and GPU work as normal processes.
- Cons: Different tool per OS. Linux is strong; macOS is deprecated and coarse; Windows unknown. More security code for us to get right. Shares the host kernel.

### Option D: MicroVMs (Firecracker, Cloud Hypervisor) and gVisor
**Plain summary:** Each module runs in a tiny virtual machine with its own kernel. gVisor is related but different: it is an "application kernel" in user space that sits between a container and the host (https://github.com/gvisor/gvisor ; https://gvisor.dev/docs/).
- Tools: Firecracker uses "the Linux Kernel Virtual Machine (KVM) to create and run microVMs" (Apache-2.0: https://github.com/firecracker-microvm/firecracker); Cloud Hypervisor, a VMM for modern cloud workloads (https://github.com/cloud-hypervisor/cloud-hypervisor ; https://www.cloudhypervisor.org/).
- Pros: Strongest isolation (separate kernel). Good for a future shared server.
- Cons: Firecracker needs Linux with KVM; it does not run directly on macOS or Windows. More setup and memory. GPU pass-through is complex [UNVERIFIED]. Too heavy for a one-user laptop.

### Option E: Process-only (no sandbox)
**Plain summary:** Run the module as a separate process with no OS limits. Rely on the trust label and the permission list as a promise.
- Pros: Simplest. No setup.
- Cons: The permission list is not enforced. A hostile module can read files and secrets. ADR-0005 already rejected "no sandbox" for third-party code. Acceptable only for built-in signed modules and local dev mode, with a clear warning.

## Comparison (plain)

| Backend | Install needed | Linux | macOS | Windows | Native / Python | GPU | Isolation strength |
|---|---|---|---|---|---|---|---|
| WASM (Wasmtime) | None (in core) | Yes | Yes | Yes | Only if it compiles to WASM | Inference via wasi-nn (CUDA, OpenVINO) | Strong (capabilities) |
| Container | Docker/Podman | Yes | Via Linux VM | Via Linux VM [UNVERIFIED detail] | Yes | Possible [UNVERIFIED] | Strong (shared kernel) |
| OS-level | None | Strong (Landlock, seccomp, bwrap, nsjail) | Deprecated Seatbelt, coarse network | Unknown | Yes | Yes (normal process) | Medium |
| MicroVM | KVM + VMM | Yes (KVM) | No (direct) | No (direct) | Yes | Hard | Strongest |
| Process-only | None | Yes | Yes | Yes | Yes | Yes | None |

## Recommendation

**Tiered isolation behind one `SandboxPort`.** [OUR ANALYSIS]

1. **Default: WASM (Wasmtime + component model).** Most tool modules (text, HTTP, file transforms) run here. Nothing extra to install. Same on every OS. This answers Q17 for most users: **no container runtime is needed unless they install a module that needs one.**
2. **Container when needed:** native code, GPU, or Python (for example the Laya sidecar fallback from ADR-0003). The UI tells the user before install: "This module needs Docker or Podman." Prefer Podman (daemonless) where possible [OUR ANALYSIS].
3. **OS-level later:** Landlock + seccomp (or bubblewrap/nsjail) on Linux as a lighter path for native modules. On macOS, only after a review of the deprecation risk.
4. **MicroVM: not now.** Revisit if the harness becomes multi-user or shared.
5. **Process-only: built-in signed modules and dev mode only**, with a visible warning.

The module manifest names the backends it supports. The core picks the strongest backend that is available and that the module supports. If none fits, the core refuses to run the module and explains why. The permission list is enforced the same way through `SandboxPort` in every tier.

## Consequences
- Good: Most users never install Docker. Strong default on every OS. Python and GPU still possible.
- Good: One port, many backends, which matches ADR-0006.
- Bad: More backends to build, test, and security-review. Each tier needs its own escape tests.
- Bad: Module authors must target WASM for the default tier, which is harder for Python authors.
- Done: ADR-0005 status set to "Amended by ADR-0008".
- Follow-up: Write the `SandboxPort` trait and manifest `backends` field in `../design/security-and-sandboxing.md`. Dev Security writes escape tests per tier.

## Architecture lesson

One size of fence does not fit every module. Put **one interface** (the sandbox port) in front of **several enforcement backends**, and choose the backend per module by what it needs. Default to the backend that is strongest **and** cheapest for most cases, and escalate only when a module really needs more. That keeps security high without making every user pay the highest cost.

## Decision outcome (2026-11-29)

1. **One port, many adapters.** The core defines `SandboxPort` (a Rust trait, ADR-0006). Each backend is an adapter.
2. **Shipped adapters:**
   - **WASM (Wasmtime): default** for third-party modules.
   - **Container** when a module needs native code, a GPU, or Python. Podman and Docker are both supported adapters.
   - **OS-level** (Landlock + seccomp, bubblewrap, nsjail on Linux): later. **macOS: skip `sandbox-exec`; Mac uses WASM or containers (Q20, Nov 29, 2026, 9:32 AM CT).**
   - **Process-only:** built-in signed modules and dev mode only, with a visible warning.
3. **Per-profile override.** A technical user can change the default sandbox per profile, for example "always use containers" or "Podman, not Docker". The override can only pick an adapter that the module's manifest supports. **Weaker-than-minimum overrides are ALLOWED WITH WARNING (Q21, Zachary, Nov 29, 2026, 8:47 AM CT; this replaces the earlier PROPOSED "no"):** (a) the warning names exactly what extra access the module could reach under the weaker adapter (specific folders, network, system calls, devices, secrets); (b) the user must confirm; (c) the override is logged (who, when, which module, which profile, which adapter); (d) it applies per module, per profile only; (e) it is revocable at any time; (f) the core still enforces the permission list (rule 5). See PRD R-SAFE-11 to R-SAFE-14.
4. **Custom adapters as plug-ins.** A technical user can write a new sandbox adapter, for example Firecracker (https://github.com/firecracker-microvm/firecracker) or gVisor (https://github.com/gvisor/gvisor), as a plug-in that implements `SandboxPort`.
5. **The core always enforces the permission list.** Whatever adapter runs the module, the core checks every grant (files, network, secrets, shell) against the module's manifest and the user's approval before it asks the adapter to apply it, and it logs the result. An adapter adds a barrier; it never replaces the core's check.
6. **Highest trust tier for sandbox adapters.** A sandbox adapter controls the fence for other modules, so it must be in the highest trust tier (built-in or signed at the top tier, per the security design). An adapter below that tier cannot load. The UI shows a strong warning when a user installs a custom adapter.

## Zachary's pick (2026-11-29)

**Pick:** Tiered, swappable sandbox plug-in. `SandboxPort` with adapters: WASM default via Wasmtime, container when native code, GPU, or Python is needed (Podman or Docker), OS-level later. Per-profile default override. Custom adapters (for example Firecracker, gVisor) as plug-ins. Core enforces the permission list for every adapter. Sandbox adapters need the highest trust tier.

**Pros:**
- Most users install nothing extra: WASM runs inside the core on Linux, macOS, and Windows.
- Native, GPU, and Python modules still work, through a container.
- Power users choose their own isolation per profile, or bring their own (microVM, gVisor).
- Security does not depend on adapter quality alone: the core checks every permission first.
- The sandbox itself follows the product idea: it is a swappable module.

**Cons:**
- More adapters to build, test, and security-review; each tier needs escape tests.
- A custom adapter is very powerful; a bad one could weaken isolation. The top-trust-tier rule and warnings reduce, but do not remove, this risk.
- Per-profile overrides add configuration that users can get wrong; the UI must explain them. Weaker-than-minimum overrides lower isolation for that module; the exact-access warning, log, and revoke control limit but do not remove this risk.
- Module authors must target WASM for the default tier, which is harder for Python authors.

**Architecture lesson (to explain to an employer):**
> I treated the sandbox as a plug-in, not a fixed technology. The core defines one sandbox port and ships adapters: WebAssembly by default because it needs no install and works on every OS, and containers for modules that need native code, a GPU, or Python. Power users can switch the default per profile or write their own adapter, like Firecracker. Two rules keep it safe: the core checks every permission itself before any adapter runs, so security never depends on the adapter alone, and only the highest trust tier may provide a sandbox adapter, because whoever builds the fence controls the fence. The lesson: make the mechanism swappable, but keep the policy check in the trusted core.
