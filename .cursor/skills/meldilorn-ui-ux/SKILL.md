---
name: meldilorn-ui-ux
description: "Use when you design, change, or review any user-facing surface of Meldilorn (desktop app, planned localhost browser UI, startup and error text, docs)."
---
Load ux-laws and ui-deslop first. This skill adds project rules and never weakens them.

## Surfaces
- Desktop: a Leptos CSR page (`app/meldi-ui`) in a Tauri 2 shell (`app/meldi-shell`).
- Localhost browser: planned for the same UI. The README lists it as not yet product code.
- Mobile: none in the MVP, according to the UI spec. A phone view for approvals is a later priority.
- MCP: planned. The README lists MCP tools as not yet product code.
- Terminal: the default shell build prints the app version. Startup errors go to stderr.
- Docs: Markdown, including the mdBook source in `docs/`.

## Users
- Technical users change modules in code. Non-technical users change the same parts in the UI.
- The owner and non-technical users edit the same saved, versioned harness profile.

## Visual identity or output style
- The product page uses native HTML elements: headings, paragraphs, labels, inputs, and buttons.
- The desktop window title is "Meldilorn". Its initial size is 800 by 600, and the user can resize it.
- The desktop content security policy allows styles, scripts, and images from the app itself only (`'self'`).
- `spikes/s2b/assets/app.css` is a spike. Its values are not a product theme. The README says spikes are not the product.
- Product brand colors, palette, and fonts: TBD: confirm with Zachary.

## Key components and patterns
- Simple mode uses forms and templates. `section_ids(false)` returns `profile-list` and `profile-editor`.
- Advanced mode adds the workflow graph, the diff, and loop depth.
- The page also has starters, versions, network needs, tools, policy, persona, a model picker, and a hosted model panel.
- Each control pairs a plain label with one sentence of help.
- Rules for tool actions are allow, ask, and deny. A tool row shows its permission before the user enables it.
- Approvals show the exact action and its inputs, with Allow or Deny.
- Saving creates a version. History shows a plain diff and rollback.
- The UI reaches the core only through `UiPort`. The shell handles saves.

## Tone
- Use plain words for non-technical users. Write docs in ASD-STE100.
- Simple mode examples: "Save a version", "This step needs the network", "Ask me first", and "Stay on this computer".
- Errors name the failed action or its cause, for example "An outside edit stops this save." and "The profile was not copied."

## Accessibility
- Simple mode targets WCAG 2.2 level AA. The spec marks this target as PROPOSED.
- Keep `lang="en"` and the viewport setting in `app/meldi-ui/index.html`.
- Use visible labels connected to inputs, as in `<label for="copy-to">`.
- Test keyboard use, accessible names, and contrast before any claim of compliance.

## Do
- Read `docs/design/ui-ux-spec.md` and separate its draft plans from implemented behavior.
- Keep simple-mode help to one sentence that ends with a period.
- Show tool permissions before the user enables a tool.
- Show hosted models as offline when the network is down.
- Ask for a separate confirmation before memory sharing. Name the extra access before a weaker sandbox override.
- Show the core's plain-language reason for a trust rejection or a policy denial.
- Mark planned features and targets as proposed in docs.

## Don't
- Don't use "Git", "lockfile", "WASM", or "port" in simple mode. Advanced mode may use them with one sentence of help.
- Don't put a workflow graph on the first screen of simple mode.
- Don't replace a trust rejection or policy denial with a generic "something went wrong".
- Don't present a missing policy rule as allow. A missing manifest means deny.
- Don't access models, files, or secrets directly from the UI.
- Don't use `inner_html` in the page. A test checks that `app/meldi-ui/src/main.rs` does not contain it.
- Don't write keys or key material to files or logs.

## TBD
- Product brand colors, palette, and fonts: TBD: confirm with Zachary.
- Final output formats for the planned MCP tools and localhost browser UI: TBD: confirm with Zachary.

## Evidence
Springerstine/Meldilorn at commit `b2183a6`:
- `README.md`, `AGENTS.md`, `docs/design/ui-ux-spec.md`
- `app/meldi-shell/tauri.conf.json`, `app/meldi-shell/src/main.rs`
- `app/meldi-ui/index.html`, `app/meldi-ui/src/main.rs`, `app/meldi-ui/src/screen.rs`
- `app/meldi-ui/src/advanced.rs`, `app/meldi-ui/src/tools_panel.rs`
- `spikes/s2b/assets/app.css`
