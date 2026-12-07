# Design: Spike S3 sandbox sketch

## 4. Proposed design

The spike crate is `spikes/s3-sandbox`. The root workspace lists it. `app/` stays unchanged.

One fixture manifest grants read of `/granted/ok.txt`. Network is `none`. Shell is false. The secret list is empty. The backend list is `wasmtime`, `podman`, and `docker`.

`Core::apply` and `Core::start` check the manifest and the owner approval. A failed check returns before the port method runs. A spy port counts calls.

Wasmtime 48 runs the guest with one `--dir` preopen. The argv sets `inherit-network=n`, `tcp=n`, `udp=n`, `http=n`, `listenfd=n`, `allow-ip-name-lookup=n`, and `tls=n`. The argv has no `gdbstub` and no `tcplisten`. Source: https://github.com/bytecodealliance/wasmtime/releases/tag/v48.0.11

Podman and Docker run a static probe. The flags are `--network=none`, `--user 65534:65534`, `--read-only`, `--cap-drop=ALL`, and `--security-opt=no-new-privileges`. The volume is the grant directory, read-only. The host marker file is not a volume. The argv has no `-p` and no `--publish`. A second row uses the same flags and omits the socket seccomp file, so the log can show a loopback bind.

The container tier reads `/usr/share/containers/seccomp.json` from package `golang-github-containers-common` 0.57.4+ds1-2ubuntu0.2. It denies `socket`, `socketpair`, `bind`, `listen`, `connect`, `accept`, and `accept4`. A missing base file stops the tier before the module starts.

Each tier writes one JSON-RPC 2.0 request to the module stdin and reads one JSON object from stdout. The method is `probe`. The id is 1. Framing is one JSON value plus a newline. Source: https://www.jsonrpc.org/specification

The host reads `/proc/net/tcp` and `/proc/net/tcp6`. It keeps rows whose state is `0A`. The tier report stores the set difference.

## 5. Alternatives

A loopback bind inside `--network=none` still succeeds on Podman 4.9.3 and Docker 29.1.3. The first run recorded that. The seccomp deny closes that path for this spike. The spike does not replace the product adapter choice.

## 6. Testing

Unit tests cover the core check and the argv shape. The tier test runs Wasmtime, Podman, and Docker. The result file stores the measured rows.
