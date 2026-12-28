# Tasks: Offline only and readiness on the page

- [x] 1. Save and load `offline_only` in the profile version (covers R-OFF-5).
- [x] 2. Keep the flag through history, copy, export, import, and save conflict choices. A rollback keeps offline only on when the current flag is true and the old flag is false or missing (covers R-OFF-5, R-PROF-3, R-PROF-4, R-PROF-5).
- [x] 3. Refuse a non-local run or resume and record the refusal. Keep `check_network_grant` as a hook (covers R-OFF-5).
- [x] 8. Refresh the page flag after rollback, copy, and import. Keep a hand tick on a new name, including after typing through a saved name. Clear the hand tick when a profile opens from the list. Say the network list appears after a save, including on page load (covers R-OFF-5, R-OFF-6).
- [x] 4. Keep local loopback model calls working while offline only (covers R-OFF-1, R-MDL-1).
- [x] 5. Show the saved flag and the readiness list on the page (covers R-OFF-6, R-UI-1, R-UI-3).
- [x] 6. Tests for each EARS criterion.
- [x] 9. Parse loopback URLs strictly. Clear a pause on save and rollback. List the saved offline flag without a false fallback (covers R-OFF-5, R-OFF-6).
- [ ] 7. Update docs; archive delta into specs/.
