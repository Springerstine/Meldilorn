# Proposal: Simple mode core controls

## Why

Simple mode still uses a Tools text field, a Model text field, and a run Prompt field. The UI spec names a tool catalog, a policy editor, a prompt and persona screen, and a model picker. R-TOOL-1, R-SAFE-1, R-PRM-1, R-MDL-1, and R-MDL-4 need those controls. Wave 0 freezes the shared contracts so later workers can build the three surfaces.

## What changes

The profile file gains optional top-level `prompt`, `persona`, and `policy`. A missing `prompt` or `persona` loads as empty text. A missing `policy` loads as no stored rules. The encoder writes all three. `schema_version` stays 0.

The tool catalog lists `read_note` and `list_notes`. Each row says the tool stays on this computer. Any other tool name needs the network.

`UiPort` gains read methods for the catalog, the policy rows, the persona view, and the local model picker. Saves stay shell commands.

The local model picker writes `ModelRef` on the profile. It may rewrite `config/local-model.json`. The store rule stays `http://127.0.0.1` and ports 11434 and 8080.

Hosted models stay design only. ADR-0023 is PROPOSED. This wave adds no key-store crate and no hosted client.

## Capabilities

- New: `simple-mode-controls`: R-TOOL-1, R-SAFE-1, R-PRM-1, R-MDL-1, R-MDL-4, R-UI-1, R-UI-3, R-UI-4, R-OFF-3, R-OFF-5.

## Appetite

One contract-freeze wave. No new external crate.

## No-gos

- No hosted client and no key-store crate until ADR-0023 is ACCEPTED.
- No MCP.
- No new listener.
- No weight pin.
- No schema version bump.
- No secret value in a profile file or a log.
- Wave 0 does not build the three page surfaces.

## Impact

`meldi-core`, `meldi-store`, `meldi-shell`, and `meldi-ui`. Dev Security reviews the endpoint rewrite and the later hosted path. Dev Design reviews the labels.
