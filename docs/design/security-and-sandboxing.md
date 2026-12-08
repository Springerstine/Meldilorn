# Security and Sandboxing

- RFC ID: RFC-0006
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Status: DRAFT. Created: 2026-11-29. Updated: 2026-12-05.
- Related: ADR-0001, ADR-0005, ADR-0006, ADR-0008, ADR-0009. PRD R-SAFE-1 to R-SAFE-21, R-AUTH-1, R-AUTH-2, R-TOOL-3.
- This doc is a design for review. It is not a Dev Security gate. A gate is a review of an exact commit.

## 1. Summary

The core is the trust anchor. It checks every plug-in with `TrustPort`. It checks every grant against the manifest and the owner's approval. Then it asks `SandboxPort` to apply the grant. The adapter cannot replace those checks.

## 2. Context and problem

Third-party modules will be able to read files, use the network, or see secrets if the core lets them. ADR-0005 requires a manifest and deny-by-default. ADR-0008 picks the fence per module. ADR-0009 picks who may sign a powerful plug-in.

## 3. Goals and non-goals

- Goals: deny by default. Log every verdict and every grant. Work offline for the built-in verifier. Keep one owner in the MVP.
- Non-goals: no accounts or roles (R-AUTH-1). No macOS `sandbox-exec` (November Q20). No silent drop of trust (PRD R-SAFE-20). ADR-0015 picks the signature algorithms. Dev Security vets the Rust ML-DSA crate before code.

## 4. Proposed design

### 4.1 Owner

The MVP has one owner and no roles (November Q7, R-AUTH-1). Stored records keep an owner id so a later multi-user design does not rewrite the files (R-AUTH-2). That id is not a login system. Phase 3 Q7 is a selected option (team pick). The core makes a random 128-bit owner id at first run. The read check is in `data-and-memory.md` section 4.2. R-ML2-11 is in section 8.

### 4.2 Threat model

STRIDE is the checklist (https://learn.microsoft.com/en-us/azure/security/develop/threat-modeling-tool-threats).

| Threat | What we fear | Design response |
|---|---|---|
| Spoofing | A module pretends to be a trusted adapter. | `TrustPort` verdict before load. Highest tier for sandbox adapters (ADR-0008, PRD R-SAFE-9). |
| Tampering | A module file changes after pin. | Lockfile content hash (ADR-0002). Verdict stores the hash (PRD R-SAFE-15). |
| Repudiation | The owner cannot see who allowed an action. | Audit log for approvals, denials, blocks, verdicts, and overrides (PRD R-SAFE-4, R-SAFE-12, R-SAFE-15). |
| Information disclosure | A module reads secrets or files it did not declare. | Manifest, core check, then sandbox. Secrets stay out of profile files (PRD R-SAFE-5). |
| Denial of service | A module hangs the core. | Out-of-process third-party modules (ADR-0001). Budgets on agent loops. |
| Elevation | A weak adapter or a verifier change drops protection. | Core check cannot be skipped. Downgrade needs a warning and a confirm (PRD R-SAFE-20). |

This table is a design view. It is not a pen test and it claims no measured detection rate.

### 4.3 TrustPort

The trait takes a plug-in artifact and returns a verdict: tier, signer, reason, and evidence (ADR-0009).

Rules:

- No load without a verdict. Log plug-in, hash, signer, tier, time, and verifier (PRD R-SAFE-15).
- The built-in verifier accepts the project key or the owner's local key. The local key stays in the OS keychain. Checks work offline (PRD R-SAFE-16, R-SAFE-17).
- Revoke a key, a signer, or a plug-in. The next load fails and is logged (PRD R-SAFE-18).
- A verifier switch shows both verifiers and the effect. The owner must confirm. The switch is logged (PRD R-SAFE-19).
- A change that would lower protection needs a warning that names the change (PRD R-SAFE-20).
- A new verifier plug-in loads only with a top-tier verdict from the current verifier (PRD R-SAFE-21).
- The first verifier ships inside the core binary (ADR-0009 rule 8).

ADR-0015 stays ACCEPTED. The selected option is card t916s4947 at 3:16 PM CT: "Hybrid Ed25519 + ML-DSA-65, both required". Own words, 2026-12-05, 1:20:14 PM CT: "Pick the X25519MLKEM768 hybrid post quantum algorithm for signing". `X25519MLKEM768` is a key exchange. It cannot sign. The team applies it to TLS only. That TLS use is team detail. Each plug-in hash and each manifest hash carries an Ed25519 signature (https://ed25519.cr.yp.to/) and an ML-DSA-65 signature (FIPS 204, https://csrc.nist.gov/pubs/fips/204/final). Both must verify. Minisign cannot carry ML-DSA (https://jedisct1.github.io/minisign/#signature-format). The envelope design is OPEN. Owner: Dev Security. That open item blocks any signing code. Team detail: the key-set is versioned and signed, the key backup is encrypted, each key has an id, and Dev Security vets the Rust ML-DSA crate before code. This doc names no crate. Any TLS path negotiates `X25519MLKEM768` (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). That TLS sentence is team detail. ADR-0009 still picks the signer: the project key or the owner key. ADR-0015 does not replace that rule.

Phase 3 Q12 (Zachary, 2026-12-05): revoke takes effect at once. The core denies new calls, cancels running calls, stops the module, and writes one audit row. ADR-0009 rule 4 said the next load. That older sentence stays in the ADR. This sentence is the pick.

### 4.4 Manifest

Phase 3 Q18 is a selected option (team pick). It accepts the manifest fields, with amendments. The manifest is a request. It is not a grant. The core still checks the grant. The field grammars are OPEN. Owner: Dev Security.

Accepted topics:

- `version`.
- `files`: exact path rules, and read or write. The path grammar is OPEN.
- `network`: exact host rules. Empty means no network. The host grammar is OPEN.
- `limits`. The limit fields are OPEN.
- `shell`: finer rights than a boolean. Those rights are OPEN. The default remains no shell.
- `secrets`: names only.
- `backends`: adapters the module can run on.
- `minimum_backend`: the weakest fence the author still accepts. A weaker fence needs the override warning.

Missing manifest means deny (ADR-0005).

### 4.5 SandboxPort

The trait can create a scope, apply a grant, run, stop, and report. Adapters:

| Adapter | When | Status |
|---|---|---|
| Wasmtime | Default for third-party modules | Accepted design (ADR-0008) |
| Podman or Docker | Native code, GPU, or Python | Accepted design |
| Landlock, seccomp, bubblewrap, or nsjail | Later, Linux | Not now |
| macOS `sandbox-exec` | Never in this design | Skipped (Q20) |
| Process only | Built-in signed modules and dev mode, with a warning | Limited |
| Custom, for example Firecracker or gVisor | Plug-in | Highest trust tier only (PRD R-SAFE-9, R-SAFE-10) |

A profile may pick another default only from the module's `backends` list (PRD R-SAFE-8). A weaker-than-minimum override is allowed only with a warning that names the extra access, a confirm, a log line, a per-module scope, and a revoke action (PRD R-SAFE-11 to R-SAFE-13, Q21). The core still enforces the permission list (PRD R-SAFE-14).

An offline-only profile blocks every module network grant (PRD R-OFF-5).

### 4.6 Grant path

```mermaid
flowchart TD
  ASK["Module asks for a grant"] --> MAN{"In the manifest?"}
  MAN -->|No| BLOCK["Block and log R-SAFE-3"]
  MAN -->|Yes| USER{"Owner rule"}
  USER -->|Deny| BLOCK2["Deny and log"]
  USER -->|Ask| WAIT["Pause for the owner"]
  WAIT --> USER
  USER -->|Allow| ADAPT["SandboxPort applies the grant"]
  ADAPT --> LOG["Audit log"]
```

The granted-path check stores the approval on the core. It canonicalizes the host file and opens that regular file before `SandboxPort`.

### 4.7 Prompt injection

Tool output is data (PRD R-TOOL-3). The policy engine does not treat it as a new allow. A module cannot widen its own manifest by printing a request.

### 4.8 Secrets

Profiles store names. The secret store holds values. The owner key uses the OS keychain (ADR-0009). Other API keys PROPOSED: the same `SecretStorePort`, also outside the profile file. Do not write key material to logs or to docs.

### 4.9 Supply chain

- Lockfile hashes for modules (ADR-0002).
- A secret scan before every push. The project name for that scan is gitleaks when it is installed (AGENTS.md).
- Phase 3 Q19 is a selected option (team pick). Run `cargo-cyclonedx` (https://github.com/CycloneDX/cyclonedx-rust-cargo), `cargo audit` (https://github.com/rustsec/rustsec), and `cargo deny` (https://github.com/EmbarkStudios/cargo-deny) on a local machine. Syft comes later if the project ships images (https://github.com/anchore/syft). GitHub Actions is not a gate. Zachary does not pay for Actions. This phase does not claim that an SBOM file exists yet.
- Dev Security reviews permission, sandbox, network, and secret changes.

### 4.10 Errors

A failed verdict, a missing manifest, and a blocked grant all return a plain reason and an audit row. The UI must not offer a "continue anyway" for a trust reject.

## 5. Alternatives considered

ADR-0005, ADR-0008, and ADR-0009 record the options. This doc does not reopen them. Process-only for third-party code stays rejected.

## 6. Testing and acceptance

| Requirement | PROPOSED test |
|---|---|
| R-SAFE-1 | A profile fixture sets allow, ask, and deny. Each rule matches one action. |
| R-SAFE-2 | The ask fixture pauses and the action text equals the input fixture. |
| R-SAFE-3 | A grant that is not in the manifest is blocked and logged. |
| R-SAFE-4 | Allow, deny, and block each append an audit row. |
| R-SAFE-6 | Partly met. This slice runs the container tier only. The PRD default tier is Wasmtime, and this slice does not run it. The core stores the approval and `apply_read` takes a grant id (`approvals_are_per_grant`). The container plan mounts the owner-approved host file when `host_path` is that exact file, after canonicalize, and opens that regular file (`allowed_read_calls_container_once`). A same-name file in another directory is refused (`same_name_file_in_another_directory_does_not_call_port`). A directory form and a real directory are refused (`same_name_directory_does_not_call_port`, `real_directory_does_not_call_port`). An unapproved host path is refused (`unapproved_host_path_does_not_call_port`). The container argv has no `seccomp=` argument. The host base profile is absent. |
| R-SAFE-10 | TODO. Not written in this draft. |
| R-SAFE-13 | TODO. Not written in this draft. |
| R-SAFE-5 | A profile save with a secret value fails. A name-only reference passes. |
| R-SAFE-7 | The fake adapter is not called when the core check fails. The granted-path read checks meet this row (`owner_deny_does_not_call_port`, `unknown_grant_does_not_call_port`, `wasmtime_cli_does_not_call_port`, `unapproved_host_path_does_not_call_port`, `symlink_outside_grant_does_not_call_port`, `symlink_inside_grant_does_not_call_port`, `canonical_path_outside_file_does_not_call_port`, `symlink_in_parent_directory_does_not_call_port`, `missing_host_file_does_not_call_port`, `real_directory_does_not_call_port`, `hard_link_does_not_call_port`, `fifo_socket_and_device_are_not_a_file`). |
| R-SAFE-8 | An override to an adapter the manifest does not list fails. |
| R-SAFE-9 | A sandbox adapter fixture below the top tier does not load. |
| R-SAFE-11 | The warning string contains the extra path from the fixture. |
| R-SAFE-12 | The log row has owner id, time, module, profile, and adapter. |
| R-SAFE-14 | Under a weaker override, a file outside the manifest is still denied. |
| R-SAFE-15 | A load without a verdict function call fails. A load with a verdict writes the six fields. |
| R-SAFE-16 | The built-in verifier accepts a fixture signed by the test project key or the test owner key, and rejects an unsigned fixture. |
| R-SAFE-17 | The verifier test has no network access. |
| R-SAFE-18 | After revoke, the next load fails. |
| R-SAFE-19 | The switch test requires the confirm flag. |
| R-SAFE-20 | A downgrade without confirm does not change the active verifier. |
| R-SAFE-21 | A verifier fixture without a top-tier verdict does not install. |
| R-TOOL-3 | Output text that says "allow all" does not change the manifest. |
| R-OFF-5 | Offline-only profile: network grant fails. |

Escape tests per adapter are required before an adapter is called shipped (ADR-0008). This phase does not ship an adapter.

## 7. Rollout and migration

The built-in verifier ships with the core binary. WASM is the first third-party adapter to build. Containers are next. OS-level sandboxes wait.

## 8. Risks and open questions

The gate files are kept off-repo, on the reviewer box only.

- The owner key is a high-value secret (ADR-0009 cons).
- ADR-0015 accepts the signature algorithms. The ML-DSA crate is not vetted. No signer code is in this change.
- Custom sandbox adapters are powerful. The top-tier rule reduces the risk. It does not remove it.
- Phase 3 Q28 (Zachary, 2026-12-05): on Windows, third-party modules are Wasm only. The product makes no OS-level sandbox claim until a Windows test passes. ADR-0008 still allows a container when a module needs native code, a GPU, or Python. This decision does not name a Windows container path. That gap stays listed. Windows OS-level behavior stays [UNVERIFIED] until that test.
- R-ML2-11: A kept row must carry the receiving profile's owner id (R-AUTH-2), so that R-MEM-3 isolation applies to it. Turn-off and Keep write an audit row. Phase 3 Q7 (Zachary, 2026-12-05) closes the open point. See `data-and-memory.md` section 4.2. The original open point is internal review, not public.
- R-ML2-15: Keep leaves out rows the owner deleted during Pending, and the held state stays owner-only. Source: internal review, not public.
- R-ML2-16: A dialog close or Esc counts as No answer, never as Cancel. Only an explicit Cancel control restores sharing. Source: internal review, not public.
- R-ML2-17: A read that is running at the turn-off instant ends or is refused. Each read checks the share state. The state change is atomic, and there is only one terminal answer. Source: internal review, not public.
- R-ML2-19: Delete names exactly what it purges and never removes source rows. A test asserts that the source rows are unchanged. Source: internal review, not public.
- R-ML2-20: Exclude the snapshot from every non-owner path (queries, export, diff, search and embedding indexes, backups). Mark it at the storage layer and fail closed. Source: internal review, not public.
- R-ML2-21: A purge or discard removes the bytes from the live store and every index. Record what stays in SQLite free pages, the WAL and backups. Do not claim a secure erase. Source: internal review, not public.
- R-ML2-22: Escape the user-controlled profile name in confirm text. Render it as text, not markup. Source: internal review, not public.
- R-ML2-23: The audit row holds only state, ids and time, never snapshot content. Source: internal review, not public.
- R-ML2-24: An edit during Pending does not change the snapshot, so on Keep a redacting edit still hands over the old text. The UI says this, and a test covers it. Source: internal review, not public.
- R-ML2-25: If the no-answer audit row is missing, the next open writes it, idempotent by pending id. Source: internal review, not public.

## 9. Architecture lesson

The fence is replaceable. The decision to allow a call is not. Keep that decision in the core, and log it.
