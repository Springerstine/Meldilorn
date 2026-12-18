# ADR-0014: Core process and bind address

- Status: ACCEPTED (2026-12-05)
- Date: 2026-12-05
- Owner: Dev Networking. Reviewers: Dev Security, Dev Architect.
- Format: MADR (https://adr.github.io/madr/)
- Related: ADR-0006, ADR-0007, ADR-0010. Phase 3 Q5 and Q21. PRD R-NFR-2, R-UI-4. `../design/deployment.md`. `../design/phase3-build-plan.md`.
- **Selected option (not the team pick):** The core always runs as a localhost service. Zachary overrode the team on Q5. One owner-set private bind address is allowed later. Zachary overrode the team on Q21. Picked 2026-12-05.

## Context and problem

The desktop UI, the browser UI, and a self-host install must reach one core. ADR-0007 left two shapes open. The core could run inside the Tauri process, or as a local service. The default listen address is localhost (PRD R-NFR-2). A private-network path was PROPOSED and not specified. P3-0 ships a Tauri shell with no http plugin. That scaffold does not listen.

## Decision drivers

- Desktop, browser, and self-host use the same core.
- The UI reaches the core only through `UiPort` (PRD R-UI-4).
- The default bind is loopback. A public bind is out (PRD NG5).
- The socket needs authentication before it listens. Dev Security designs that check.
- Offline use stays required (PRD R-OFF-1). A listen on loopback is not a startup call to the internet.

## Options

### Option A: Link the core into the desktop process

**Plain summary:** The Tauri process contains the core. The browser UI is a second program or a second mode.
- Pros: No socket in the desktop case. One process to install.
- Cons: The browser UI and the self-host install need a second way to reach the core. The team option was this split, or a free choice. Zachary overrode it.

### Option B: The core always runs as a localhost service

**Plain summary:** One core process listens on loopback. The desktop UI, the browser UI, and self-host connect through `UiPort`.
- Pros: One core for every UI. The shell can restart without a second copy of the engine. The bind stays on loopback.
- Cons: The socket needs auth before it listens. P3-0 has no http plugin and does not listen. A later slice must add the listen. The Tauri capability list and the CSP test must change in that slice. They do not change in P3-0.

### Option C: Owner chooses in-process or service

**Plain summary:** A setting picks the process shape.
- Pros: A desktop user can avoid a socket.
- Cons: Two shapes to test. The UI port would hide a fork that is easy to get wrong.

### Option D: Loopback only, forever

**Plain summary:** The core refuses every non-loopback address.
- Pros: The smallest network surface.
- Cons: A self-hoster on a private network cannot bind a chosen address. Phase 3 Q21 asks for that address later.

### Option E: One owner-set private bind address

**Plain summary:** The selected option is "write an ADR now for one owner-set private address". The refuse list, the auth rule, the TLS group, and "no vendor overlay" are team detail. The socket requires auth. TLS is 1.3 only. `X25519MLKEM768` is required on endpoints we control (RFC 10024, https://www.rfc-editor.org/rfc/rfc10024). Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. `X25519MLKEM768` is a key exchange. It cannot sign. The IANA group id is `0x11EC`. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. No vendor overlay is required.
- Pros: A private server can listen on one chosen address. Addresses outside the allow rule are refused. The hybrid group is a published TLS 1.3 mechanism (RFC 10024, August 2026).
- Cons: The build is later. Auth and the TLS stack are not in this ADR's code. A wrong allow rule would expose the core. A slice that adds a listener must cite the Dev Security gate file.

### Option F: A required vendor network overlay

**Plain summary:** A named overlay product is the only private path.
- Pros: The overlay product brings its own access control.
- Cons: The product would depend on one vendor. Phase 3 Q21 says no vendor overlay.

## Decision outcome

**Option B now. Option E is the later private path. Option A and Option F are not the pick.**

**Selected option (not the team pick), phase 3 Q5.** The card text is "always run the core as a localhost service".

**Team detail (phase 3 Q5).** The desktop UI, the browser UI, and self-host connect through `UiPort`. The default bind is loopback. The socket needs auth. Design that auth with Dev Security before the socket listens. The Tauri "no http plugin" line is the shell capability. It is not a ban on a later loopback socket. P3-0 does not listen.

**Listen gate.** The slice that adds a listener cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation. This gate covers the first core-listen slice and the P3-12 exit test. The P3-12 listener cites Dev Security gate GATE-meldilorn-pr25-8597fa2-DS.md, sha256 6ac60196fd1480f85d375bf0f4847450c55c69b7a59962982e11a340f25308e2, PASS WITH SHOULDS, 2026-12-14. The file is not public.

**Temporary deviation, Dec 17, 2026.** Zachary Springer picked Decision 2 Option A on Dec 17, 2026. Option A is the narrow Tauri IPC plus the PQ TLS listener on `/health`. The desktop shell starts the loopback listener on boot for `/health`. The page calls three Tauri commands: `list_profiles`, `save_profile`, and `run_profile`. The bearer token and the cert pin stay in Rust memory. The page does not receive them. This is a temporary deviation from the rule that every UI connects through `UiPort`. A later slice can put the page back on that port.

**Loopback TLS.** The loopback listener uses PQ TLS 1.3. There is no exception. The only key exchange is X25519MLKEM768. The only cipher suite is TLS13_AES_256_GCM_SHA384. There is no classical fallback. The bind string is `127.0.0.1` only. The listener refuses `::1`. The model client accepts `::1`. The listener refuses `::1`. That split is intended. The certificate signature is ECDSA P-384 with SHA-384. That classical signature is carry LM-2. The client pin covers it. Owner decision: Zachary Springer chose Option D in the Dev Tech Lead chat, 2026-12-14 11:18 CT, relayed by Dev Tech Lead. Option D in that sentence is the hand-written certificate encoding. It is not Option D in the list above. The private bind in the Q21 team detail is still later. This loopback rule does not add ChaCha20-Poly1305 and does not add a classical group.

**Selected option (not the team pick), phase 3 Q21.** The card text is "write an ADR now for one owner-set private address".

**Team detail (phase 3 Q21).** The core refuses `0.0.0.0`, `::`, and an empty value. Auth is required. TLS is 1.3 only. `X25519MLKEM768` is required on endpoints we control. Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. `X25519MLKEM768` is a key exchange. It cannot sign. The IANA group id is `0x11EC`. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. No vendor overlay. The bind value is an IP literal. The core does not accept a hostname. The core does not do a DNS lookup. It normalizes an IPv4-mapped IPv6 address (`::ffff:a.b.c.d`) to IPv4 before the range check. It allows loopback, RFC 1918 (https://www.rfc-editor.org/rfc/rfc1918), 169.254.0.0/16 (RFC 3927, https://www.rfc-editor.org/rfc/rfc3927), `fc00::/7` (RFC 4193, https://www.rfc-editor.org/rfc/rfc4193), and `fe80::/10` (RFC 4291, https://www.rfc-editor.org/rfc/rfc4291) with a scope id. It refuses 100.64.0.0/10 (RFC 6598, https://www.rfc-editor.org/rfc/rfc6598), multicast, the unspecified addresses, and every public address. A port-forward can expose a private address. Dev Security covers that case in the socket-auth design. This ADR does not build that path.

RFC 4193 section 3.1 names the prefix `fc00::/7` (https://www.rfc-editor.org/rfc/rfc4193). The L bit set to 1 means the prefix is locally assigned. That half is `fd00::/8`. The L bit set to 0 may be defined later. That half is `fc00::/8`. This note calls the L=0 half reserved. The allow rule stays `fc00::/7`. That prefix is the recorded team detail. Section 8 of the same RFC says IANA assigned `fc00::/7`. A narrower `fd00::/8` rule would drop the L=0 half. This ADR does not make that cut.

Phase 3 Q20 is the self-host command. It is recorded in `../design/deployment.md`. The required command starts the core binary on loopback. It does not require a container runtime. An optional Compose file may come later. That file binds `127.0.0.1` only. This ADR does not replace that sentence.

## Consequences

- Good: One core process serves every UI.
- Good: The default bind cannot be every interface.
- Bad: P3-0's scaffold has no core socket. The first core-listen slice must cite the Dev Security gate file before it adds a listener.
- Bad: The private bind is a decision without code. A listener without that citation skips the gate.
- ADR-0007 said the core can run inside the Tauri process or as a local service. This ADR closes that sentence. The original ADR-0007 words stay in that file. The update there points here.

## Impact on slices

- P3-0 stays a window. It loads local files. It has no http plugin. It does not start the core socket. The CSP test and the page-load list do not allow that socket yet.
- The first core-listen slice is the first slice that opens a socket. That slice cites a Dev Security gate file. The citation has the path and the sha256. The file approves the socket-auth design. The slice review checks the citation.
- Team detail: that slice extends the CSP and the page-load test when the listen exists. P3-0 does not.
- P3-12 documents the self-host command as the core binary on loopback. If that slice adds a listener, it uses the same citation check. The private bind waits for a later build.

## Architecture lesson

Run one core and let every UI call it through a port. Accept an IP literal only. Allow loopback, RFC 1918, 169.254.0.0/16, `fc00::/7`, and `fe80::/10`. Refuse every other address. The `fc00::/7` rule stays. The Q21 note above says why. Cite the Dev Security gate file before a listener ships.

## Selected option (not the team pick), 2026-12-05

**Selected option (not the team pick), Q5:** "always run the core as a localhost service".

**Selected option (not the team pick), Q21:** "write an ADR now for one owner-set private address".

**Team detail:** `UiPort`, loopback, auth, the refuse list, no vendor overlay, the IP range rules above, and the listen-gate citation. TLS is 1.3 only. `X25519MLKEM768` is required on endpoints we control. Clients offer it first. There is no silent classical-only fallback. A third-party fallback is logged and flagged to Zachary. `X25519MLKEM768` is a key exchange. It cannot sign. The IANA group id is `0x11EC`. The AEAD is AES-256-GCM or ChaCha20-Poly1305. The hash is SHA-384, SHA-512, or SHA-3. The CSP note and the slice notes above are team detail.

**Pros:**
- Every UI shares one core.
- The public bind values are refused by rule.
- The hybrid TLS group is a published mechanism (RFC 10024).

**Cons:**
- The P3-0 shell does not speak to a core socket yet.
- Auth is a gate before the first listen.
- The private path is specified and not built.

**Architecture lesson (to explain to an employer):**
> I kept one core process on loopback and put every UI behind the same port. I refused the bind values that listen on every interface. I left a single private address for later, with auth and a hybrid TLS group, and I did not require a vendor network product.
