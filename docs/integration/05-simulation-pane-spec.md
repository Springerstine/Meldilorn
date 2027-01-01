# Simulation pane spec

Status: design for future work.

Related documents: [ADR-0025](ADR-0025-meldilorn-backend.md), [Roadmap](01-roadmap.md), [Daemon API spec](02-daemon-api-spec.md), [Module manifest spec](03-module-manifest-spec.md), [AGInt client spec](https://github.com/Springerstine/AGInt/blob/main/docs/integration/02-client-spec.md).

## Pane model

Simulation panes behave like the Grok Build terminal pane (D4).

- Opening a simulation adds a tab or a split pane in the same workspace, next to chat.
- The pane can split, maximize and close.
- A simulation never opens in a separate OS window.
- The pane uses the panel id `sim-pane`.
- The workspace layout tree is defined in the [AGInt client spec](https://github.com/Springerstine/AGInt/blob/main/docs/integration/02-client-spec.md).

Pane parts, from mockup 04:

- A tab in the tab strip, with a close control.
- A header with the run name, the run state as text, maximize and close.
- A viewport with the rendered result.
- Controls: Play, Pause, Step and Reset.
- A timeline scrubber with the current frame.
- A parameters panel with Apply and reset.

## Lifecycle

1. The user selects **Open simulation pane** on a simulation card in chat, or starts a run from a Simulations channel.
2. AGInt calls `POST /v1/modules/{id}/runs`.
3. The host checks the module permissions and any owner approval.
4. The host starts the container read-only, with `--cap-drop=ALL` and `--network=none`.
5. The host returns `run_id` and `pane_type`. AGInt opens a tab or split pane bound to `run_id`.
6. The pane receives the render stream on `GET /v1/runs/{run_id}/render`.
7. When the user closes the pane, AGInt sends `:detach` or `:stop`, as `on_close` in the manifest says.
8. A detached run keeps going in the daemon. A new pane can attach to it.

Because the daemon is a separate process (D1), a run keeps going when the AGInt window closes or crashes.

## Render streaming

Containers have no GPU or display access. There is no `/dev/dri` passthrough.

| Mode | How it works | Pros | Cons |
|---|---|---|---|
| Scene description (default) | The container streams typed geometry, point clouds or field slices. AGInt draws them with WebGL2 on the local GPU. | Smooth local orbit and zoom, low bandwidth, no container GPU | Needs a scene schema and a renderer in the webview |
| Rendered frames (fallback) | The container draws pixels on the CPU and streams PNG, WebP or RGBA frames to a canvas. | Works with any headless plotter | More bandwidth, and camera moves need a round trip |

- WebGL2 is the baseline on WebView2, WKWebView and WebKitGTK. WebGPU is an optional upgrade. [UNVERIFIED] WebGPU support varies by platform.
- The rendering default is the proposal from Architecture review. It is not verified against how Grok Build renders inside its panes. [UNVERIFIED]
- The scene schema is not designed yet. [UNVERIFIED]

Transport:

- Control stays on JSON-RPC 2.0 over stdio.
- Render data uses a length-prefixed binary stream on FD 3, so large payloads do not hit `JSONRPC_LINE_MAX` or block cancel commands.
- The host sends the data to AGInt over PQ TLS 1.3 (D2). The AGInt bridge pushes it to the pane through `tauri::ipc::Channel`.
- The proposed maximum chunk size is 4 MiB. Performance review confirms it.

## Backpressure

- Frame mode: the host keeps a bounded ring buffer of 2 to 4 frames and drops the oldest frame. The latest frame wins, and memory stays bounded.
- Scene mode: the pane sends `frame_ack` credits. A slow pane pauses emission.
- The host limits the rate of each run.

## Content security

- Container bytes are untrusted data.
- The host validates headers, size caps and rate limits.
- The pane renders only pixel buffers or validated typed-array data.
- The pane never renders module-supplied HTML, CSS or JS.
- The webview uses a strict Content Security Policy (CSP) that blocks inline script and remote sources.

## Crash handling

- If a container crashes, its pane shows an error banner with the run name and the cause.
- Other panes and chat keep working.
- The host removes the stopped container (`--rm`).
- The user can restart the run from the pane. [UNVERIFIED] The restart control is a proposal.
- If the daemon stops, every pane shows that the daemon is down.

## Acceptance criteria

- A simulation opens as a tab or split pane next to chat, and no OS window opens.
- The pane splits, maximizes and closes.
- Scene mode renders with WebGL2. Frame mode renders on a canvas when scene mode is not available.
- Backpressure keeps memory bounded under a slow pane.
- The pane rejects module-supplied HTML, CSS and JS.
- A container crash affects only its own pane.
- A run survives the close of the AGInt window.
