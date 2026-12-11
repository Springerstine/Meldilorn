# Tasks: Built-in trust verifier

- [x] 1. Parse the v1 envelope in the core (covers R-SAFE-16).
- [x] 2. Verify Ed25519 and ML-DSA-65 in `meldi-local` (covers R-SAFE-15, R-SAFE-16).
- [x] 3. Deny a bad envelope, a bad signature, an unknown key, a revoked key, a low generation, and an unreadable list (covers R-SAFE-17).
- [x] 4. Record the scope-name rule for P3-8 and P3-9. Do not implement it.
