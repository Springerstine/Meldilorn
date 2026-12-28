# Tasks: Simple mode core controls

- [x] 1. Freeze `prompt`, `persona`, and `policy` on the profile file (covers R-PRM-1, R-SAFE-1).
- [x] 2. Load missing fields as empty text or no stored rules (covers R-PRM-1, R-SAFE-1).
- [x] 3. Keep the loop rule: stored rule, else declared Ask, else Deny (covers R-SAFE-1).
- [x] 4. Freeze catalog rows for `read_note` and `list_notes` (covers R-TOOL-1).
- [x] 5. Add `UiPort` read methods. Keep saves as shell commands (covers R-UI-4).
- [x] 6. Allow a rewrite of `config/local-model.json` under the store rule (covers R-MDL-1, R-MDL-4).
- [x] 7. Declare Wave 1 modules. Do not build the three surfaces.
- [x] 8. Write ADR-0023 as PROPOSED. Add no hosted crate (covers R-MDL-2, R-OFF-3, R-OFF-5, R-SAFE-5).
- [x] 9. Tests for each Wave 0 EARS criterion.
- [x] 10. Wave 1 builds the three surfaces.
- [ ] 11. Update docs; archive delta into specs/.
