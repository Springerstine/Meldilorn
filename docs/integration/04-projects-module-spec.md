# Projects module spec

Status: design for future work. The schema is a proposal for Dev Data review in Phase 0.

Related documents: [ADR-0025](ADR-0025-meldilorn-backend.md), [Roadmap](01-roadmap.md), [Module manifest spec](03-module-manifest-spec.md), [Daemon API spec](02-daemon-api-spec.md), [AGInt UI/UX and mockups](https://github.com/Springerstine/AGInt/blob/main/docs/integration/03-ui-ux.md).

## Purpose

Projects is an in-house project management module in the style of Linear. It runs as a first-party Meldilorn module with id `projects`. It uses local hosting and local storage only. It does not connect to Linear or any other outside service.

## Features

- Issues, projects and cycles.
- List and board views.
- Keyboard-first controls.
- A command palette (`cmdk`), opened with Cmd K or Ctrl K.

## Entities

The fields come from the mockups and the product goal. Dev Data review sets the final schema.

| Entity | Proposed fields | Source |
|---|---|---|
| Issue | `id` (for example AGM-14), `title`, `description`, `status`, `priority`, `assignee`, `estimate`, `cycle_id`, `project_id`, `parent_issue_id`, `created_at`, `updated_at` | Mockups 02 and 03 |
| Project | `id`, `name`, `description`, `status` | Product goal. [UNVERIFIED] fields |
| Cycle | `id`, `name` (for example "Cycle 4"), `start_date`, `end_date` | Mockup 02 |
| Label | `id`, `name` (for example "simulation", "notebook") | Mockup 02 |
| Sub-issue | An issue with `parent_issue_id` set | Mockup 03 |
| Activity | `id`, `issue_id`, `actor`, `action`, `created_at` | Mockup 03 |

Status values in the mockup: Backlog, Todo, In progress, In review, Done.

Priority appears as an icon on cards. [UNVERIFIED] The priority levels are not defined.

Assignees in the mockups are example users: "you", "agent", "researcher-1" and "researcher-2".

## Views

| View | Panel | Content |
|---|---|---|
| Board | `board` | Columns by status, with issue cards |
| List | `board` | Issues grouped by status, sorted by issue id |
| Issue detail | `issue-panel` | Status, priority, assignee, cycle, labels, description, sub-issues and activity |
| Command palette | `cmdk` | Actions, issues and navigation |

The channel column for Projects lists views (All issues, My issues), cycles and labels.

## Keyboard model

The shortcuts below are proposals. [UNVERIFIED] The owner has not approved a shortcut set.

| Key | Action |
|---|---|
| Cmd K or Ctrl K | Open the command palette |
| Arrow keys or J and K | Move the selection |
| Enter | Open the selected issue |
| Esc | Close the palette or the issue panel |
| C | Create an issue |
| L | Switch to list view |
| B | Switch to board view |

Every main action must also be in the command palette.

## Storage

- The module has its own embedded local SQLite database (D3).
- The Meldilorn host opens the database and limits its path to the local app data directory, through the declared `storage` capability.
- The database uses WAL mode and versioned migrations.
- Dev Data review chooses the SQLite crate, WAL tuning, FTS5 indexes and the table schema in Phase 0.

### Proposed tables (for Dev Data review)

```text
issues(id, title, description, status, priority, assignee, estimate,
       cycle_id, project_id, parent_issue_id, created_at, updated_at)
projects(id, name, description, status)
cycles(id, name, start_date, end_date)
labels(id, name)
issue_labels(issue_id, label_id)
activity(id, issue_id, actor, action, created_at)
schema_migrations(version, applied_at)
```

## Security and network

- The module runs in the container sandbox with `network: false`.
- The module gets no secrets.
- A network capture during Projects use shows no outside calls.

## Acceptance criteria

- Create, read, update and delete for issues, projects and cycles work offline.
- Data persists after a restart of the app and of the daemon.
- List and board views show the same data.
- Every main action works from the keyboard.
- No outside network calls occur.
