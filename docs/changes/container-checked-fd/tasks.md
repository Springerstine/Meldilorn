# Tasks: Container checked fd

- [x] 1. Bind the container volume to the checked fd. Re-check that path in the same call (covers R-SAFE-6, R-SAFE-7).
- [x] 2. Restore the parent-symlink canonicalize compare (covers R-SAFE-7).
- [x] 3. Match the test-seam `cfg` on the seam and the call site (covers R-SAFE-7).
- [x] 4. Test `canonical_matches` false for `/a/b`, `/a/bc`, and the root. Document the case-only fail-closed rule (covers R-SAFE-7).
- [x] 5. Drop the adapter string from `CoreError::Adapter`. Do not implement `Debug` for `FileRule`, `Manifest`, `PathHoldPlan`, or `OpenedGrant` (covers R-SAFE-7).
- [x] 6. State the I/O map for a symlink loop. Do not add an ELOOP variant (covers R-SAFE-7).
- [x] 7. Tests for each EARS criterion (covers R-SAFE-6, R-SAFE-7).
- [ ] 8. After merge, archive the delta into `docs/specs/sandbox-port/spec.md`.
