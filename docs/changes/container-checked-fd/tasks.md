# Tasks: Container binding fails closed

- [x] 1. Fail closed on every platform. Return `NoHandoff`. Emit no mount (covers R-SAFE-6, R-SAFE-7).
- [x] 2. Fail closed on the macOS path in its own branch (covers R-SAFE-6).
- [x] 3. Drop `Clone` on `PathHoldPlan`. Store no fd number. Keep runtime argv in the adapter (covers R-SAFE-7).
- [x] 4. Tests for Linux, macOS, and a stale plan (covers R-SAFE-6, R-SAFE-7).
- [x] 5. Keep P3-1 / PR3-3 open until a spike proves the mount (covers R-SAFE-6).
- [ ] 6. After merge, archive the delta into `docs/specs/sandbox-port/spec.md`.
