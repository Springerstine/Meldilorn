# ADR-0009: Trust verification (TrustPort with swappable verifier plug-ins)

- Status: ACCEPTED (2026-11-29)
- Date: 2026-11-29
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Format: MADR (https://adr.github.io/madr/)
- Resolves: open question Q22. Related: ADR-0005, ADR-0006 (ports), ADR-0008 (sandbox adapters need the highest trust tier).
- **Zachary's pick: TrustPort with swappable verifier plug-ins; start adapter = project key OR owner's local key (OS keychain), all decisions logged and revocable.** Picked Nov 29, 2026, 8:51 AM CT.

## Context and problem (plain words)

Some plug-ins are very powerful. A sandbox adapter builds the fence for other modules (ADR-0008). The harness needs a way to decide **"is this plug-in trusted enough for the top tier?"** The way we check signatures will change over time (local keys today; maybe Sigstore or two-key later). So the check itself must be swappable, like every other part (ADR-0006).

## Decision drivers
- Works fully offline (PRD R-OFF-1).
- Power users can run their own top-tier plug-ins (for example a home-made Firecracker adapter).
- Every trust decision is visible, logged, and revocable.
- The checking method can change without a core change.
- No silent loss of trust protection.

## Options (signing methods; from `../open-questions.md` Q22)

### Option 1: Project key only
**Plain summary:** Only plug-ins signed with the project's release key get the top tier.
- Pros: Strongest central control. Simple to explain.
- Cons: Power users cannot run their own top-tier adapters without the project signing them.

### Option 2: Project key OR owner's local key
**Plain summary:** A plug-in gets the top tier if it is signed by the project key or by a key the owner made on this machine. The local key is stored in the OS keychain.
- Pros: Power users can sign and run their own adapters. Works offline. Still a deliberate act (sign, then install).
- Cons: If the owner's key or keychain is compromised, an attacker can sign a plug-in. Mitigation: logging, revocation, and confirmation.

### Option 3: Per-install allowlist of hashes
**Plain summary:** The owner lists exact plug-in hashes allowed on this install.
- Pros: Exact. No keys.
- Cons: Every update needs a new hash. Weak audit trail. Easy to get wrong.

### Option 4: Sigstore keyless
**Plain summary:** Sign with a short-lived certificate tied to an identity and record it in a public transparency log. Sources: https://www.sigstore.dev/ ; https://docs.sigstore.dev/cosign/signing/overview/
- Pros: No long-lived keys to lose. Public, auditable record.
- Cons: Needs network to sign and, by default, to verify [UNVERIFIED: offline verification options not checked]. Conflicts with offline-first unless results are cached.

### Option 5: Two-key
**Plain summary:** A plug-in needs two signatures (for example project + owner).
- Pros: Hardest to abuse.
- Cons: Most friction. Blocks home-made adapters unless the project signs them.

### Option 6: Confirm-only
**Plain summary:** No signature; the owner confirms a warning.
- Pros: Easiest.
- Cons: A warning is not a control.

### Architecture options (how the check is built)
- **A. Hard-code one method in the core.** Pros: simplest. Cons: changing the method needs a core change; contradicts ADR-0006.
- **B. `TrustPort` with swappable verifier plug-ins.** Pros: methods 1-5 become adapters; new methods swap in without core change. Cons: the verifier is itself a plug-in that must be trusted (bootstrap problem; see rule 6).

## Decision outcome

**Architecture B, with Option 2 as the first (built-in) verifier adapter.**

1. **`TrustPort`** is a Rust trait in the core (ADR-0006). A verifier adapter takes a plug-in artifact and returns a **verdict**: trust tier, signer identity, reason, and evidence.
2. **Start adapter: "project key OR owner local key".** The owner's local key is created on this machine and stored in the OS keychain (for example via the Rust `keyring` crate, 4.2.0: https://github.com/open-source-cooperative/keyring-rs [UNVERIFIED: fit not tested]). Works offline.
3. **The core always checks and logs the verdict.** No plug-in loads at any tier without a verdict from the active verifier. The core records each verdict (plug-in, hash, signer, tier, time, verifier) in the audit log.
4. **Everything is revocable.** The owner can revoke a key, a signer, or a single plug-in at any time. Revocation takes effect on the next load, and the core stops running plug-ins that lost their tier [design detail: whether running plug-ins stop at once is for the security design].
5. **Switching the active verifier needs explicit owner confirmation.** The UI shows the current and new verifier, what changes, and logs the switch.
6. **A verifier cannot lower trust silently.** If a new verifier, a config change, or a revocation would lower protection (for example accept more signers, or accept unsigned plug-ins), the core shows a warning that names the change and needs owner confirmation; the change is logged.
7. **Verifier plug-ins must be signed at the top tier by the currently active verifier.** A new verifier can only be installed if the current one gives it a top-tier verdict.
8. **Bootstrap:** The first verifier (Option 2 adapter) ships **built in** to the core binary, so trust starts from the signed release itself. Release signing is a deployment item.
9. **Future adapters** (Sigstore keyless, two-key, allowlist, others) plug in through `TrustPort` with no core change, under rules 5-7.

## Consequences
- Good: Offline trust today; better methods later without a rewrite.
- Good: Every trust decision is auditable and reversible.
- Good: Same pattern as `SandboxPort` (ADR-0008): mechanism swappable, policy enforced in the core.
- Bad: The owner's local key becomes a high-value secret. The keychain, logging, and revocation reduce but do not remove this risk.
- Bad: Verifier changes need careful UX so that owners understand what they confirm.
- Follow-up: Key format and signature scheme, revocation list format, and `TrustPort` trait sketch in `../design/security-and-sandboxing.md`. Release signing in `../design/deployment.md`.
- **Update (2026-12-05):** Phase 3 Q11 accepts hybrid signatures in ADR-0015. That ADR does not replace the signer rule in this file (project key or owner key). It adds Ed25519 and ML-DSA-65. Both must verify. Phase 3 Q12 closes the open detail in rule 4. Revoke denies new calls, cancels running calls, stops the module, and writes one audit row. Rule 4's original "next load" words stay above so the change is visible.

## Zachary's pick (2026-11-29)

**Pick:** `TrustPort` with swappable verifier plug-ins. Start adapter = project key OR owner's local key (OS keychain). Every trust decision logged and revocable. Future adapters (Sigstore keyless, two-key, others) swap in without core change. Core always checks and logs the verdict; switching the verifier needs explicit owner confirmation; a verifier cannot lower trust silently; verifier plug-ins must be signed at top tier by the current verifier; the first verifier ships built in.

**Pros:**
- Works offline now; power users can trust their own adapters.
- Upgrade path to Sigstore or two-key with no core change.
- Full audit trail and revocation.
- Strong rules against silent downgrades.

**Cons:**
- The owner key is a single high-value secret.
- More UX work for verifier switches and downgrade warnings.
- The bootstrap verifier is tied to the core release; a flaw in it needs a core release to fix.

**Architecture lesson (to explain to an employer):**
> I made trust verification a port, just like sandboxing. The core asks one question through the trust port: "what tier does this plug-in get, and why?" A verifier plug-in answers. Today it accepts the project key or the owner's own key from the OS keychain, which works offline. Later, Sigstore or two-key verifiers can swap in without changing the core. The core never skips the check, logs every verdict, and refuses silent downgrades. The tricky part is the chain of trust: a verifier must be approved by the current verifier, so the very first one ships inside the signed core binary. The lesson: make the mechanism swappable, keep the policy in the core, and always know where your chain of trust starts.
