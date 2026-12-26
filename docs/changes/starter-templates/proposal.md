# Proposal: Starter templates on the page

## Why

The core already ships three starter templates. The simple page does not show them. A non-technical owner cannot start a profile from a template. R-UI-1 asks for forms and templates. R-PROF-7 asks for the three starters.

## What changes

The page lists the three starters. Each starter has a name and one sentence of help. The owner picks one. The shell saves that starter as a profile. An unknown template id is refused. The error does not echo the id.

Resume loads the profile and opens the audit file before it takes the held pause. An audit setup error leaves the pause in place.

## Capabilities

- New: `starter-templates`: R-UI-1, R-PROF-7.
- Modified: `agent-loop-run`: a resume setup error keeps the pause.

## Appetite

One product slice. No new external crate.

## No-gos

- No MCP and no stdio protocol.
- No new listener.
- No localhost browser UI.
- No product sandbox adapter.
- No weight pin.
- No prompt, answer, note text, or tool input in the audit log.

## Impact

`meldi-shell` and `meldi-ui`. Dev Security reviews the new commands and the resume order.
