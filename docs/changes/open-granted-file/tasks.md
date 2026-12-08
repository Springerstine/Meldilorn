# Tasks: Open one granted host file

- [x] 1. Store the read approval on the core. `apply_read` takes a grant id (covers R-SAFE-7).
- [x] 2. Canonicalize the host file. Refuse a symlink that leaves the grant, a canonical path outside the granted file, a missing file, and a directory (covers R-SAFE-7).
- [x] 3. Open one regular host file read-only. Call `SandboxPort` only after that open (partly covers R-SAFE-6, covers R-SAFE-7).
- [x] 4. Leave `seccomp=` off the container argv. The host base profile is absent (partly covers R-SAFE-6).
- [x] 5. Tests for each EARS criterion (partly covers R-SAFE-6, covers R-SAFE-7).
- [x] 6. Update the docs that still say the core is absent or that canonicalize waits.
- [ ] 7. After merge, archive the delta into `docs/specs/sandbox-port/spec.md`.
