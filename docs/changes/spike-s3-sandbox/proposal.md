# Proposal: Spike S3 sandbox sketch

## Why

PRD section 7 places spike S3 before the MVP. ADR-0008 is accepted. The spike has no result yet. The product still has no sandbox adapter.

## What changes

The spike adds a `SandboxPort` sketch in the root spike workspace. One manifest fixture is the input for Wasmtime, Podman, and Docker. The core checks each grant before it calls the adapter. Each tier runs one JSON-RPC 2.0 exchange on stdio. The result records each tested field. It does not say every manifest field is enforced.

## Capabilities

- New: `sandbox-spike`: a spike result for the sandbox tiers.
- Modified: none in the product specs.

## Appetite

One spike run. The result file records pass or fail for each tier.

## No-gos

- No product adapter.
- No edit under `app/`.
- No signature code. ADR-0015 stays unimplemented here.
- No listen port in the spike command line.
- No product host-protocol crate. ADR-0016 keeps that code out of this phase. The spike records one stdio round trip only.

## Impact

Sandbox behavior and permission checks. Dev Security reviews this change. The spike stores no secret value. Secret grants are names only.
