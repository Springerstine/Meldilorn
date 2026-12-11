# Design: Safety rules

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-10.
- Related: R-SAFE-1, R-SAFE-2, R-SAFE-3, R-SAFE-4, R-SAFE-5, R-SAFE-14, R-TOOL-3. `docs/design/security-and-sandboxing.md` section 6. `docs/design/phase3-build-plan.md` P3-4.

## 4. Proposed design

### 4.2 Components and responsibilities

`SafetyProfile` holds the declared actions, the file list, and the secret names. `PolicyPort` answers the rule. `AuditPort` stores the row. `MemoryPolicy` and `MemoryAudit` are test adapters. Each one keeps a `Vec`. The manifest is a request. The core checks it before a rule runs. Ask returns a pause. It does not run the action. It still writes one Ask row. No matching rule is Deny. Tool output is ignored.

### 4.3 Interfaces and contracts

`Rule`, `Decision`, and `Outcome` use the names Allow, Ask, and Deny.

`check` takes a `PolicyPort` and an `AuditPort`. A declared action uses its rule. No rule means Deny. An undeclared action returns `NotDeclared` and appends a Deny row. Allow, Ask, and Deny each append one row. `AuditPort::append` returns `Result`. A failed append returns `Err` before Allow, Ask, or Deny.

`check_file` denies a path that is not in the file list. A weaker override does not add that path. The check does not branch on the override flag.

`save_secret` takes `SecretName`. SecretName holds names only. It does not hold a secret value. The name matches `[A-Za-z0-9_.-]{1,64}`. A value-like string is rejected.

`ingest_tool_output` does not change rules or files.

### 4.5 Error handling

`SafetyError::NotDeclared` is a missing manifest grant. The error does not store a secret. A failed append is `AuditFailed`. A bad label is `BadLabel`.

### 4.6 Security and privacy

The audit row stores the owner id, the outcome, and a short label. The label is at most 256 bytes. The filter rejects `char::is_control`, U+202A through U+202E, U+2066 through U+2069, U+200B, U+0085, U+2028, and U+2029. It also rejects every Unicode format character (General Category Cf), Unicode 16.0.0 (https://www.unicode.org/Public/16.0.0/ucd/extracted/DerivedGeneralCategory.txt). That set includes U+200C, U+200D, U+200E, U+200F, U+061C, U+FEFF, and U+2060. `SafetyProfile::new` uses the same filter and the same length cap for the owner id. `declare` rejects a bad label. A bad label is not stored. A rejected label still writes one Deny row. The stored label is `rejected-label`. If that append fails, the result is `AuditFailed`. The caller does not get Allow, Ask, or Deny. `AuditRow` copies the owner id from the profile. Callers do not pass an owner id into the row. The row does not store a secret value. Audit signing is hybrid Ed25519+ML-DSA-65 (ADR-0015). This slice does not sign. It does not open a listener. It does not emit a mount.

## 6. Testing and acceptance

Each EARS criterion in `specs/safety-rules/spec.md` names a test in `app/meldi-core/src/safety.rs`.
