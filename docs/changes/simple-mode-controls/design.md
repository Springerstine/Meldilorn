# Design: Simple mode core controls

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-28.
- Related: R-TOOL-1, R-SAFE-1, R-PRM-1, R-MDL-1, R-MDL-4, R-UI-4, R-OFF-5. ADR-0002. ADR-0012. ADR-0022. ADR-0023 is ACCEPTED.

## 4. Proposed design

### 4.2 Components and responsibilities

Wave 0 freezes the contracts. Wave 1 fills `tool_catalog`, `persona`, `model_picker`, the shell command modules, and the page panels.

The UI crate has no `lib.rs`. `app/meldi-ui/src/main.rs` declares the page modules.

### 4.3 Interfaces and contracts

`Profile` holds `prompt`, `persona`, and `policy`. `policy` is a map from tool name to `allow`, `ask`, or `deny`.

`Profile::loop_rule` returns Deny when the tool is not on the profile list. Else a stored rule wins. Else a declared tool is Ask.

`UiPort` adds:

- `tool_catalog`
- `policy_rules`
- `persona_view`
- `model_picker`

Saves stay shell commands. `save_profile` is the pattern.

`LocalEndpointConfig::rewrite` replaces `config/local-model.json`. `write` still refuses an existing file.

### 4.4 Data and state

The codec accepts the old keys, plus any of `offline_only`, `prompt`, `persona`, and `policy`. It rejects any other key. The encoder writes `offline_only`, `prompt`, `persona`, and `policy`. `schema_version` stays 0.

Copy, export, import, and a page save keep the new fields. A page save that does not edit those fields keeps the saved values.

### 4.5 Error handling

A bad `policy` value is a codec refuse. A bad endpoint URL is `EndpointError::Url`.

### 4.6 Security and privacy

The profile file holds no API key. Hosted work waits for ADR-0023. The endpoint rewrite keeps the store loopback rule. `url_is_loopback` stays the strict PR 50 parser.

## 5. Alternatives considered

The owner picks settled the store keys, the catalog text, the picker write, and the `UiPort` read methods. This design follows those picks.

## 6. Testing and acceptance

Each EARS criterion in `specs/simple-mode-controls/spec.md` has a Wave 0 test, or a Wave 1 page test after the surfaces exist.

## 8. Risks and open questions

ADR-0023 lists the hosted key-store and TLS choices that stay open.
