# ADR-0015: Hybrid signatures for plug-ins and manifests

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev Security. Reviewers: Dev Architect, Dev Networking.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0009. Phase 3 Q11. PRD R-SAFE-15, R-SAFE-16. `../design/security-and-sandboxing.md`.
- Status stays ACCEPTED.
- **Selected option (not the team pick).** Card t916s4947, "Confirm two Meldilorn records". Shown at 1:58:13 PM CST on 2026-12-05. Answered at 3:16 PM CST. The card text is "Hybrid Ed25519 + ML-DSA-65, both required". The team pick was Ed25519 minisign only. ADR-0015 stays ACCEPTED.
- **Own words** (2026-12-05, 1:20:14 PM CST): "Pick the X25519MLKEM768 hybrid post quantum algorithm for signing". `X25519MLKEM768` is a key exchange (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). It cannot sign. The team applies it to TLS only. That TLS use is team detail.

## Context and problem

ADR-0009 picks who may sign. The signer is the project key or the owner's local key. The signature algorithm was open. A minisign-style file was a candidate. Revoke behavior for a running module is phase 3 Q12. It is recorded in the security design. This ADR decides the algorithms.

This ADR does not replace the ADR-0009 signer rule. A plug-in still needs the project key or the owner key. Each of those signatures is now a pair of algorithms.

## Decision drivers

- Offline verify (PRD R-SAFE-17).
- A quantum-resistant signature sits beside a signature reviewers already know.
- Both signatures must pass. One pass is not enough.
- The envelope must be able to hold both algorithms.
- Dev Security vets the Rust ML-DSA crate before code uses it.
- Any TLS path negotiates the hybrid key exchange from phase 3 Q11.

## Options

### Option A: Ed25519 only

**Plain summary:** One Ed25519 signature (https://ed25519.cr.yp.to/). A minisign file can carry it (https://jedisct1.github.io/minisign/).
- Pros: Small. Offline. Tools already exist. Minisign uses Ed25519.
- Cons: No post-quantum signature. Minisign's signature format is Ed25519 only (`Ed` or `ED` in its signature format, https://jedisct1.github.io/minisign/#signature-format). It cannot carry ML-DSA.

### Option B: ML-DSA-65 only

**Plain summary:** One signature from FIPS 204. The confirmed pair uses the parameter set ML-DSA-65. Zachary did not name that set first.
- Pros: A published post-quantum signature standard. FIPS 204 specifies ML-DSA (https://csrc.nist.gov/pubs/fips/204/final, 13 August 2024, https://doi.org/10.6028/NIST.FIPS.204).
- Cons: This pass confirmed the publication. It did not extract the parameter-set table from the PDF. Treat the table row as [UNVERIFIED] until Dev Security reads the PDF. A single new algorithm has fewer reviewers than a hybrid pair.

### Option C: Hybrid pair, both must verify

**Plain summary:** Each plug-in hash and each manifest hash carries an Ed25519 signature and an ML-DSA-65 (FIPS 204) signature. Verify fails unless both pass.
- Pros: A break of one algorithm does not accept the artifact. Ed25519 stays available for today's reviewers. ML-DSA-65 is the post-quantum half of the pair he confirmed.
- Cons: Two signatures to store, rotate, and test. The envelope is ours. We cannot reuse a minisign file. Dev Security must vet the Rust crate before code.

### Option D: Minisign as the envelope

**Plain summary:** Store the signature in a `.minisig` file.
- Pros: A known file layout.
- Cons: The format holds an Ed25519 signature. It does not hold ML-DSA. Option C needs a versioned envelope.

## Decision outcome

**Option C. The envelope is ours. Option D is not the carrier.**

Each plug-in and each manifest hash carries an Ed25519 signature and an ML-DSA-65 (FIPS 204) signature. Both must verify.

Minisign cannot carry ML-DSA. The project does not reuse a minisign file.

The key material is a versioned signed key-set. The backup of the key-set is encrypted. Each key has an id. This ADR does not choose the backup cipher. It does not write key bytes into the repo or into logs.

Dev Security vets the Rust ML-DSA crate before code. This ADR names no crate.

Any TLS path negotiates `X25519MLKEM768` (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). ADR-0014 uses the same group for the later private bind.

`X25519MLKEM768` is a key exchange. It cannot sign. The 1:20:14 PM CST words ask for it for signing. This ADR does not use it as a signature. The TLS sentence above is team detail.

ADR-0009 rule 4 left "stop at once" open. Phase 3 Q12 closes that detail in the security design. Revoke denies new calls, cancels running calls, stops the module, and writes one audit row. This ADR does not reopen that sentence.

## Consequences

- Good: Verify stays offline. Both algorithms must pass.
- Good: The signer rule in ADR-0009 stays. The algorithm pair is new.
- Bad: No signing code until Dev Security vets the ML-DSA crate.
- Bad: The envelope design is open. That open item blocks any signing code.
- Bad: The parameter-set name ML-DSA-65 is the decision text. The PDF table was not extracted in this pass.
- P3-4 still does not ship a signer. P3-7 does not write signing code while the envelope design is open or the crate is not vetted.

## Architecture lesson

Keep the trust port. Change the evidence it checks. Require two algorithms on one artifact so a single break is not enough. Do not reuse a minisign file. The envelope design stays open until Dev Security writes it.

## Open item

The envelope design is open. Owner: Dev Security. This open item blocks any signing code. The crate vet also blocks that code. This ADR does not draw the envelope bytes.

## Confirmation (2026-12-05, 3:16 PM CST)

**Selected option (not the team pick).** Card t916s4947, "Confirm two Meldilorn records". Shown at 1:58:13 PM CST on 2026-12-05. Answered at 3:16 PM CST. The card text is "Hybrid Ed25519 + ML-DSA-65, both required". The team pick was Ed25519 minisign only.

## Team detail

A versioned signed key-set, an encrypted key backup, and key ids stay in the record. Dev Security vets the Rust ML-DSA crate before code. Any TLS path negotiates `X25519MLKEM768` (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). `X25519MLKEM768` is a key exchange. It cannot sign. The team applies it to TLS only. That use is team detail. Minisign cannot carry ML-DSA. The envelope design is open. It is not part of the card text.

**Pros:**
- Both signatures must verify.
- A minisign file cannot hold ML-DSA.
- TLS uses a published hybrid group.

**Cons:**
- A crate vet blocks the first signer.
- The FIPS parameter-set table was not extracted here.
- Two algorithms mean two rotations.

**Architecture lesson (to explain to an employer):**
> I kept the existing rule for who may sign, and I required two signature algorithms on every plug-in hash. The old minisign file cannot hold the post-quantum signature. The envelope design is still open, and that open item blocks signing code.
