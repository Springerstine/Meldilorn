# Design: Profile pins, export, and starters

- Status: Draft.
- Date: 2026-12-11.
- Related: R-PROF-5, R-PROF-6, R-PROF-7, R-SAFE-5. Phase 3 Q7 and Q13.

## 4. Proposed design

A pin stores the module id, the version, and the SHA-384 digest of the module bytes. The digest is 96 lowercase hex characters. A missing pin fails closed. A different digest fails closed.

Export writes one strict JSON object. It may name a secret. It must not hold a secret value or a raw key. This slice rejects a payload above 65536 bytes. That cap is a slice limit. It is not a product target.

Import checks the JSON. It rewrites `owner_id` to the local 128-bit owner id. It writes one `profile-import` audit row.

The starter templates are software development, research, and CAD and simulation. They are data in `profile/templates/mod.rs`. They are not industry branches. They do not use the network. `instantiate` rejects an owner id that is not 32 lowercase hex characters. `check_pin` rejects module bytes above 65536 bytes. That cap is the same slice limit.

This slice does not add MCP or stdio code. It does not open a listener.

## SHA-384 check

The empty-input digest matches the published SHA-384 value. The source is https://en.wikipedia.org/wiki/SHA-2. The `abc` digest matches the NIST example. The source is https://csrc.nist.gov/csrc/media/projects/cryptographic-standards-and-guidelines/documents/examples/sha384.pdf.
