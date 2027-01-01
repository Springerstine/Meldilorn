# Meldilorn daemon API spec (v1)

Status: design for future work. Nothing here is built. Only `GET /health` exists today.

Related documents: [ADR-0025](ADR-0025-meldilorn-backend.md), [Roadmap](01-roadmap.md), [Module manifest spec](03-module-manifest-spec.md), [Projects module spec](04-projects-module-spec.md), [Simulation pane spec](05-simulation-pane-spec.md), [AGInt client spec](https://github.com/Springerstine/AGInt/blob/main/docs/integration/02-client-spec.md).

## Binding and transport

- The daemon binds to `127.0.0.1` only, by default (ADR-0014).
- Every connection uses TLS 1.3 with `X25519MLKEM768`. There is no classical fallback.
- The cipher suite is `TLS13_AES_256_GCM_SHA384`, as `listen.rs` enforces today.
- There is no plain Unix socket or named pipe (D2).
- The daemon allows at most 16 connections (`MAX_CONNS = 16`) and caps a request body at 64 KiB, as today. [UNVERIFIED] These limits may need review for render streams and uploads.
- The current listener rejects chunked transfer and WebSocket upgrades. SSE and binary streams need a listener change. The framing is an open item for Phase 0.

## Authentication

- The client sends a per-session 32-byte bearer token in the `Authorization: Bearer` header. The token file `listen-token` has mode `0600`.
- The client pins the daemon certificate by its SHA-384 hash (`listen-cert.sha384`).
- The daemon requires `Host: 127.0.0.1:<port>`.
- The daemon rejects `Origin: null` and cross-site `Sec-Fetch-Site` values.
- Secrets stay in `meldi-keystore`. No route returns a secret.
- Known gap: the certificate signature is ECDSA P-384 today (LM-2). It must change to Ed25519 + ML-DSA-65 to meet the signing rule.

## Versioning

- Routes start with `/v1`. `GET /health` stays unversioned.
- A breaking change creates `/v2`. The daemon can serve `/v1` and `/v2` together during a migration.
- Additive changes, such as a new optional field, do not change the version.
- `GET /v1/version` returns the API version and the daemon version. [UNVERIFIED] This route is a proposal.

## Routes

| Method and route | Purpose | Response | Phase |
|---|---|---|---|
| `GET /health` | Liveness | JSON status | Exists |
| `GET /v1/version` | API and daemon versions | JSON | 1 |
| `GET /v1/modules` | Installed modules with UI metadata | JSON list | 2 |
| `GET /v1/modules/{id}/channels` | Channels of one module | JSON list | 2 |
| `GET /v1/channels/{id}/messages` | Message history with branches | JSON tree | 1 |
| `POST /v1/channels/{id}/messages:stream` | Send, edit, branch or regenerate, and stream the reply | SSE | 1 |
| `POST /v1/runs/{run_id}:cancel` | Stop a streaming reply | JSON | 1 |
| `POST /v1/modules/{id}/runs` | Start a module run, such as a simulation | JSON with `run_id` and `pane_type` | 4 |
| `GET /v1/runs/{run_id}` | Run state | JSON | 4 |
| `GET /v1/runs/{run_id}/render` | Render stream for a pane | Binary stream | 4 |
| `POST /v1/runs/{run_id}:control` | Play, pause, step, reset, parameters, `frame_ack` | JSON | 4 |
| `POST /v1/runs/{run_id}:detach` | Close the pane and keep the run | JSON | 4 |
| `POST /v1/runs/{run_id}:stop` | Stop the run and remove the container | JSON | 4 |
| `GET /v1/projects/...`, `POST`, `PATCH`, `DELETE` | Projects module data | JSON | 3 |

The Projects routes are not designed yet. Dev Data review and Architecture review define them in Phase 0.

## Chat streaming (SSE)

Request body for `POST /v1/channels/{id}/messages:stream`:

```json
{
  "text": "Count the prime gaps up to 10^6.",
  "parent_message_id": "msg_0001",
  "mode": "send",
  "agent": "researcher-1"
}
```

- `mode` is `send`, `edit`, `branch` or `regenerate`.
- Messages form a tree by `(message_id, parent_message_id)`. Edit, branch and regenerate create sibling branches. They do not change earlier messages.
- The field names are proposals for Phase 0. [UNVERIFIED]

SSE events:

| Event | Data | Meaning |
|---|---|---|
| `message_start` | `message_id`, `parent_message_id`, `run_id` | The reply started. |
| `token_delta` | `message_id`, `text` | New text. |
| `tool_call` | `message_id`, `tool`, `status` | A tool started or finished. |
| `approval_required` | `run_id`, `action` | The run waits for owner approval. |
| `message_done` | `message_id`, `usage` | The reply finished. |
| `error` | `code`, `message` | The stream failed. |

The client can stop a stream with `POST /v1/runs/{run_id}:cancel`. The partial reply stays in the history.

## Modules endpoint

`GET /v1/modules` returns the UI metadata from each `meldi-module.json`: `id`, `version`, `rail`, `channels`, `panels`, `pane_types` and `storage`. It is read-only. It never returns secrets or host paths. See the [module manifest spec](03-module-manifest-spec.md).

## Render channel

- A container sends render data to the host on a length-prefixed binary stream (FD 3), apart from JSON-RPC control on stdio.
- The host validates headers, sizes and rates. It then streams the data to the client on `GET /v1/runs/{run_id}/render` over PQ TLS 1.3.
- The proposed maximum chunk size is 4 MiB. Performance review confirms it.
- Backpressure rules are in the [simulation pane spec](05-simulation-pane-spec.md).

## Errors

Errors use JSON:

```json
{ "error": { "code": "unauthorized", "message": "Missing or invalid bearer token." } }
```

| HTTP status | Code | When |
|---|---|---|
| 400 | `invalid_request` | The body or a parameter is not valid. |
| 401 | `unauthorized` | The bearer token is missing or wrong. |
| 403 | `forbidden` | A `Host`, `Origin` or `Sec-Fetch-Site` check failed, or the module lacks permission. |
| 404 | `not_found` | The module, channel, message or run does not exist. |
| 409 | `conflict` | The action does not fit the current state, for example a stop on a finished run. |
| 413 | `too_large` | The body is larger than 64 KiB. |
| 429 | `too_many_connections` | The connection limit is reached. |
| 500 | `internal` | The daemon failed. |
| 503 | `module_unavailable` | The module or its container is not running. |

An error during an SSE stream is sent as an `error` event, because the status is already sent.

## Acceptance checks

- A request without a valid token gets 401.
- A connection without `X25519MLKEM768` fails during the TLS handshake.
- A chat stream sends `message_start`, zero or more `token_delta` events and `message_done`, in that order.
- `GET /v1/modules` returns no secrets and no host paths.
- A render stream uses PQ TLS 1.3.
