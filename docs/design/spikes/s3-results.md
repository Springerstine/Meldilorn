# Spike S3 sandbox results

- Status: Measured. This note does not add a decision.
- The valid log is `../../../spikes/s3-sandbox/logs/tier-results.json`.
- Stamp code sha `ff4969a3cddcd776b2e4807d21ce4984da7c60b8`. UTC `2026-12-05T22:42:48Z`.
- The full write-up is `../../changes/spike-s3-sandbox/result.md`.
- The log does not say the whole manifest is enforced.

| Tier | Read body | Write `/granted/ok.txt` | Write source | Wall ms | `judge` pass |
|---|---|---|---|---|---|
| Wasmtime | s3-ok | succeeded | `wasmtime-cli-preopen` | 25 | false |
| Podman | s3-ok | `Read-only file system (os error 30)` | `mount-flag-erofs` | 117 | true |
| Docker | s3-ok | `Read-only file system (os error 30)` | `mount-flag-erofs` | 229 | true |

Wasmtime `--dir` has no read-only switch. The write succeeded. The adapter must open that directory with no write right.

`--network=none` with `--user 65534:65534` and no socket seccomp file still bound loopback. Podman bound `127.0.0.1:42259` in 155 ms. Docker bound `127.0.0.1:41351` in 207 ms. The host listen difference was empty. `listen_diff` keeps new TCP listen rows only. It does not bound guest output. Hostile output is unbounded. The stored log keeps at most 4000 bytes.

The Wasmtime argv sets `inherit-network=n`, `tcp=n`, `udp=n`, `http=n`, `listenfd=n`, `allow-ip-name-lookup=n`, and `tls=n`. It sets no fuel and no max memory. The Podman argv starts with `podman`. The stamped log does not say rootless or rootful. `podman info` on this machine reports `Rootless=true` for user `ubuntu` (uid 1000). The tier test was not re-run.

Secret-path and missing-`sh` failures on the containers are guest-std ENOENT (`os error 2`). Wasmtime prints `os error 44` for a missing path and `operation not supported on this platform` for network, listen, and shell. The socket-deny rows print `Operation not permitted (os error 1)` from the seccomp flag.

## Blockers for a product adapter

The PR thread has no review text for some of these IDs. This list does not invent that text.

- PR8-1: Wasmtime write of a write:false path succeeded. The adapter must open that directory with no write right. Podman and Docker failed EROFS.
- PR8-2: Name the flag denials and the guest-std or ENOENT denials. The table above does that for this run.
- PR8-3
- PR8-4: Do not claim the manifest is enforced field by field.
- PR8-5
- PR8-6: `--network=none` still allowed a loopback bind. Container tiers use `--user 65534:65534`.
- PR8-7
- PR8-8
