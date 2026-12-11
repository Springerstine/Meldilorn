# Tasks: Private staging copy

- [x] 1. Copy a checked fd into a private file. Directory mode `0o700`. File mode `0o600`. The caller passes the size limit (covers ADR-0019, P3-14).
- [x] 2. Delete the staged file on drop and on a failed check (covers ADR-0019, P3-14).
- [x] 3. Sweep stale staged files at the start. Fail closed on a symlink or an extra link (covers ADR-0019, P3-14).
- [x] 4. A passed check has a read-only mount plan. A failed check has no plan (covers ADR-0019, P3-14).
- [x] 5. Tests for each EARS criterion in `specs/private-staging-copy/spec.md` (covers ADR-0019, P3-14).
- [ ] 6. After merge, archive the delta into `docs/specs/private-staging-copy/spec.md`.
