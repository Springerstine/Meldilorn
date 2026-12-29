# Proposal: Module host and container sandbox

## Why

ADR-0008, ADR-0016, and ADR-0001 are ACCEPTED. Wave 3 needs a frozen contract for the container adapters, the JSON-RPC module host, and native Windows and macOS certificate roots. Wave 0 freezes those contracts so later workers can fill the stubs.

## What changes

The core gains Podman and Docker adapter stubs, a widened `SandboxPort` start path, a core check that runs before the adapter, a newline-delimited JSON-RPC host stub, and a sample echo path behind `testkit`. The hosted client gains a native-root stub for Windows and macOS.

## Capabilities

- New: `module-host-container`: R-TOOL-2, R-MOD-1, R-SAFE-6, R-SAFE-7, R-SAFE-8, R-OFF-5.

## Appetite

One contract-freeze wave. No live container spawn. No MCP client.

## No-gos

- No math module.
- No registry pull.
- Wave 0 did not add a sandbox crate. DA-P53-1 later moved the adapters to `meldi-sandbox`.
- No `secret-service` dedupe.
- No PR 52 NIT work.
- No GitHub Actions or CI change.
- Wave 0 does not wire `demo.rs` or full `lib.rs` re-exports.

## Impact

`meldi-core`, `meldi-sandbox`, and `meldi-local`. Dev Security reviews the sandbox adapters and the hosted TLS path.
