# Tasks: Safety rules

- [x] 1. Store allow, ask, and deny for one action each (covers R-SAFE-1).
- [x] 2. Ask pauses and shows the input. It does not run the action. It writes one Ask row (covers R-SAFE-2).
- [x] 3. Block an undeclared grant and append a Deny row (covers R-SAFE-3).
- [x] 4. Append one audit row for Allow, Ask, and Deny. Keep the owner id (covers R-SAFE-4).
- [x] 5. Keep a `SecretName`. SecretName holds names only. Reject a value-like string (covers R-SAFE-5).
- [x] 5a. `PolicyPort` and `AuditPort`. The `Vec` adapters are test adapters.
- [x] 5b. No matching rule is Deny and writes one audit row.
- [x] 6. Deny a file outside the manifest while a weaker override is on (covers R-SAFE-14).
- [x] 7. Ignore tool output that says "allow all" (covers R-TOOL-3).
- [x] 8. Tests for each EARS criterion in `specs/safety-rules/spec.md`.
- [ ] 9. After merge, archive the delta into `docs/specs/safety-rules/spec.md`.
