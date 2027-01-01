# Module manifest spec: meldi-module.json v1

Status: design for future work. The schema freezes in Phase 0.

Related documents: [ADR-0025](ADR-0025-meldilorn-backend.md), [Daemon API spec](02-daemon-api-spec.md), [Simulation pane spec](05-simulation-pane-spec.md), [AGInt UI/UX](https://github.com/Springerstine/AGInt/blob/main/docs/integration/03-ui-ux.md).

## Purpose

Each Meldilorn module ships a `meldi-module.json` file. The host reads it to start the module in its sandbox. The new UI fields tell AGInt how the module appears in the rail, the channels and the panes. The daemon serves these fields read-only through `GET /v1/modules`.

## Fields

| Field | Type | Required | Meaning |
|---|---|---|---|
| `schema_version` | string | Yes | Manifest schema version. Major version 1. |
| `id` | string | Yes | Stable module id, lowercase with hyphens. |
| `version` | string | Yes | Module version. |
| `module_type` | string | Yes | Maps to `ModuleContract` (`app/meldi-core/src/contract.rs`, `ACCEPTED_MAJOR = 1`). |
| `rail` | object | Yes | `label`, `icon`, `order`. The icon is a named icon from the app icon set, never an emoji. |
| `channels` | array | Yes | Each item has `id`, `label`, `kind` and optional `section`. |
| `panels` | array | No | Panels the module shows in the center or side areas. |
| `pane_types` | array | No | Pane types the module can open as tabs or split panes. |
| `capabilities` | object | Yes | Maps one to one to `PermissionManifest`: `files`, `network`, `shell`, `secrets`, `methods`, `sandbox_backends`. |
| `storage` | object | No | `engine` (`sqlite`), `quota_mb`, `migrations_dir`. |
| `entry` | object | Yes | `protocol`, `render_channel`, `image_digest`, `config_schema`. |

### Channel kinds

| `kind` | Opens |
|---|---|
| `chat` | The `chat` panel |
| `board` | The `board` panel |
| `list` | The `board` panel in list view |
| `sim` | A chat channel with simulation cards, or a `sim-pane` |

[UNVERIFIED] The kind list is a proposal for Phase 0.

### Panel ids

A panel or pane refers to a panel by id. Only these ids are valid:

| Panel id | Use |
|---|---|
| `rail` | Far-left module icons |
| `channels` | Channel list |
| `chat` | Chat messages |
| `composer` | Input area of `chat` |
| `board` | Projects list and board |
| `issue-panel` | Issue detail side panel |
| `cmdk` | Command palette |
| `sim-pane` | Simulation pane |

The draft ADR used the slot names `center-main`, `right-drawer` and `split-right`. Design review replaced them with the panel ids above. A panel uses `panel` for its id and `placement` for where it opens.

### Pane types

| Field | Type | Meaning |
|---|---|---|
| `id` | string | Pane type id |
| `title` | string | Title in the tab and pane header |
| `panel` | string | Always `sim-pane` for simulations |
| `render_mode` | string | `scene-webgl` (default) or `frames` |
| `fallback_mode` | string | `frames` when `render_mode` is `scene-webgl` |
| `default_placement` | string | `split-right` or `tab`. [UNVERIFIED] The default is not decided. |
| `interactive` | boolean | The pane accepts camera and parameter input |
| `on_close` | string | `detach` or `stop` |

## Example: simulation module

The digest and names are example values.

```json
{
  "schema_version": "1.0.0",
  "id": "eldila-storage",
  "version": "1.0.0",
  "module_type": "tool",
  "rail": { "label": "Eldila storage", "icon": "crystal-grid", "order": 30 },
  "channels": [
    { "id": "experiments", "label": "experiments", "kind": "chat", "section": "notebooks" },
    { "id": "hypotheses", "label": "hypotheses", "kind": "board", "section": "notebooks" }
  ],
  "panels": [
    { "id": "eldila-chat", "panel": "chat", "kind": "chat" }
  ],
  "pane_types": [
    {
      "id": "optical-field-3d",
      "title": "Optical Field Viewer",
      "panel": "sim-pane",
      "render_mode": "scene-webgl",
      "fallback_mode": "frames",
      "default_placement": "split-right",
      "interactive": true,
      "on_close": "detach"
    }
  ],
  "capabilities": {
    "files": ["/scratch"],
    "network": false,
    "shell": false,
    "secrets": [],
    "methods": ["eldila.run_sim", "eldila.stream_scene", "eldila.stop"],
    "sandbox_backends": ["podman", "docker"]
  },
  "storage": { "engine": "sqlite", "quota_mb": 512, "migrations_dir": "migrations/" },
  "entry": {
    "protocol": "jsonrpc-stdio",
    "render_channel": "fd3-framed",
    "image_digest": "meldi-eldila@sha256:0000000000000000000000000000000000000000000000000000000000000000",
    "config_schema": "schemas/eldila-config.v1.json"
  }
}
```

`/scratch` is a path inside the container, not a host path.

## Example: Projects module

```json
{
  "schema_version": "1.0.0",
  "id": "projects",
  "version": "1.0.0",
  "module_type": "tool",
  "rail": { "label": "Projects", "icon": "board", "order": 50 },
  "channels": [
    { "id": "all-issues", "label": "All issues", "kind": "board", "section": "views" },
    { "id": "my-issues", "label": "My issues", "kind": "list", "section": "views" },
    { "id": "cycle-4", "label": "cycle-4", "kind": "board", "section": "cycles" }
  ],
  "panels": [
    { "id": "projects-board", "panel": "board", "kind": "board" },
    { "id": "projects-issue", "panel": "issue-panel", "kind": "detail" }
  ],
  "pane_types": [],
  "capabilities": {
    "files": [],
    "network": false,
    "shell": false,
    "secrets": [],
    "methods": ["projects.list", "projects.create", "projects.update", "projects.delete"],
    "sandbox_backends": ["podman", "docker"]
  },
  "storage": { "engine": "sqlite", "quota_mb": 256, "migrations_dir": "migrations/" },
  "entry": {
    "protocol": "jsonrpc-stdio",
    "image_digest": "meldi-projects@sha256:0000000000000000000000000000000000000000000000000000000000000000",
    "config_schema": "schemas/projects-config.v1.json"
  }
}
```

The method names and the quota are proposals. [UNVERIFIED]

## Mapping to the module host

| Manifest field | Host target |
|---|---|
| `module_type`, `version`, `entry.config_schema` | `ModuleContract` |
| `capabilities` | `PermissionManifest` |
| `entry.image_digest` | `LocalImage` and `ModuleStartPlan` (`--pull=never`) |
| `rail`, `channels`, `panels`, `pane_types`, `storage` | New host-parsed metadata, served by `GET /v1/modules` |

## Validation rules

1. Reject a manifest with a major `schema_version` other than 1.
2. Reject a panel or pane that names a panel id outside the list above.
3. Reject a `rail.icon` that is an emoji.
4. Reject `capabilities.network: true` unless the owner approves it. Modules use no outside services.
5. Reject an `image_digest` that is not pinned by digest.
6. Never send host paths or secrets in `GET /v1/modules`.
