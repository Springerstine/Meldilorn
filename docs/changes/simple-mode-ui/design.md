# Design: Simple mode UI

- Status: Draft. This file is the change design. It is not a new ADR.
- Date: 2026-12-11.
- Related: R-UI-1, R-UI-3, R-UI-4. `docs/design/phase3-build-plan.md` P3-6. ADR-0007. ADR-0010.

## 4. Proposed design

### 4.2 Components and responsibilities

`UiPort` lives in `meldi-core`. `meldi-ui` draws the list and the editor from that trait. The shell already loads the page. This slice does not add a listener.

`PageProfiles` is a read-only fixture. It is not the product profile store. It does not save. The next slice: the shell owns the `UiPort` adapter. That adapter saves through the profile store.

### 4.3 Interfaces and contracts

The list shows profile names. The editor shows name, model, tools, memory, and a stay-on-this-computer control. Each control has a label and one sentence of help. The page does not show a graph. The page crate depends on `meldi-core` only.

### 4.5 Error handling

An empty list still shows the editor controls. The help text stays on the page.

### 4.6 Security and privacy

The page does not call the model client. The page does not open the file store. Host file helpers stay in the core as private items, and the memory file helpers stay in `meldi-store`. ADR-0020 records that split. Zachary approved Option B on 2026-12-11. This slice does not sign.

## 6. Testing and acceptance

Each EARS criterion in `specs/simple-mode-ui/spec.md` names a test in `app/meldi-ui`.
