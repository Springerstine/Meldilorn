# Tasks: Safety rules

- [x] 1. Store allow, ask, and deny for one action each (covers R-SAFE-1).
- [x] 2. Ask pauses and shows the input. It does not run the action (covers R-SAFE-2).
- [x] 3. Block an undeclared grant and append an audit row (covers R-SAFE-3).
- [x] 4. Append one audit row for allow, deny, and block. Keep the owner id (covers R-SAFE-4).
- [x] 5. Refuse a secret value. Keep a secret name (covers R-SAFE-5).
- [x] 6. Deny a file outside the manifest while a weaker override is on (covers R-SAFE-14).
- [x] 7. Ignore tool output that says "allow all" (covers R-TOOL-3).
- [x] 8. Tests for each EARS criterion in `specs/safety-rules/spec.md`.
- [ ] 9. After merge, archive the delta into `docs/specs/safety-rules/spec.md`.
