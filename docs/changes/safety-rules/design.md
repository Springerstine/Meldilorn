# Design: Safety rules

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: R-SAFE-1, R-SAFE-2, R-SAFE-3, R-SAFE-4, R-SAFE-5, R-SAFE-14, R-TOOL-3. `docs/design/security-and-sandboxing.md` section 6. `docs/design/phase3-build-plan.md` P3-4.

## 4. Proposed design

### 4.2 Components and responsibilities

`SafetyProfile` holds the rules, the declared actions, the file list, the secret names, and the audit rows. The manifest is a request. The core checks it before a rule runs. Ask returns a pause. It does not run the action. Tool output is ignored.

### 4.3 Interfaces and contracts

`check` uses the rule for a declared action. An undeclared action returns `Blocked` and appends a block row. Allow and deny append their own rows. Ask does not append an allow row.

`check_file` denies a path that is not in the file list. A weaker override does not add that path.

`save_secret` accepts a name. It refuses a value. The value is not stored.

`ingest_tool_output` does not change rules or files.

### 4.5 Error handling

`SafetyError::Blocked` is a missing manifest grant. `SafetyError::SecretValue` is a refused secret value. Neither error stores the value.

### 4.6 Security and privacy

The audit row stores the owner id, the outcome, and the action name. It does not store a secret value. This slice does not sign. It does not open a listener. It does not emit a mount.

## 6. Testing and acceptance

Each EARS criterion in `specs/safety-rules/spec.md` names a test in `app/meldi-core/src/safety.rs`.
