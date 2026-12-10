# Tasks: Profile store

- [x] 1. Add a strict JSON codec behind a port. Reject duplicate keys, comments, trailing commas, and leading zeros (covers R-PROF-1).
- [x] 2. Save a profile twice. Record a timestamp. Store the note only when the save sets it (covers R-PROF-1).
- [x] 3. Diff two versions that differ by one tool. Name that tool. Do not invent the phase 3 Q22 word list (covers R-PROF-2).
- [x] 4. Roll back to an earlier version. Keep the later version (covers R-PROF-3).
- [x] 5. Copy a profile to a new id and a history of one version (covers R-PROF-4).
- [x] 6. Fail the core-crate test when a PROPOSED template name is hard-coded outside a templates path (covers R-PROF-8).
- [x] 7. Stop an outside edit. Offer "Keep mine", "Keep theirs", and "Save as copy". Do not auto-merge (covers R-PROF-1).
- [x] 8. Tests for each EARS criterion in `specs/profile-store/spec.md` (covers R-PROF-1, R-PROF-2, R-PROF-3, R-PROF-4, R-PROF-8).
- [ ] 9. After merge, archive the delta into `docs/specs/profile-store/spec.md`.
