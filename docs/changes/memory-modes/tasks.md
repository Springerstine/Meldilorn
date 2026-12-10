# Tasks: Memory modes

- [x] 1. Store none, session, and long-term notes. Session notes are not saved. Stop drops them. Long-term notes remain on the next run (covers R-MEM-1).
- [x] 2. Keep one SQLite file per profile. A query for profile A does not return a row from profile B. A query without a profile id fails (covers R-MEM-3).
- [x] 3. Put an owner id on every memory row. Make a random 128-bit owner id at first run. Compare it at start. Fail closed (covers R-AUTH-2).
- [x] 4. Run the memory tests with no network use (covers R-OFF-1).
- [x] 5. Keep theirs returns Codec before a write when the decoded profile id differs from the directory (covers R-PROF-1).
- [x] 6. Tests for each EARS criterion in `specs/memory-modes/spec.md` (covers R-MEM-1, R-MEM-3, R-AUTH-2, R-OFF-1, R-PROF-1).
- [ ] 7. After merge, archive the delta into `docs/specs/memory-modes/spec.md`.
