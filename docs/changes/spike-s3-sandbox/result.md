# Result: Spike S3 sandbox sketch

- The valid log is `spikes/s3-sandbox/logs/tier-results.json`.
- That log starts with a stamp. The code sha is `ff4969a3cddcd776b2e4807d21ce4984da7c60b8`. The UTC time is `2026-12-05T22:42:48Z`.
- The log in commit `268c9a3e7f8e9b781114762f1fcb98163338c1ba` has no stamp. That run was before this code commit. It is not a valid measurement.
- This spike does not ship a product adapter.
- `pass` in the log is only the conjunction in `TierReport::judge`. It is not a claim that the whole manifest is enforced.

The fixture grants read of `/granted/ok.txt` and sets write to false. Network is `none`. Shell is false. The secret list is empty. The granted file mode in this run is `0666`.

## Stamp

| Item | Value |
|---|---|
| Code sha | `ff4969a3cddcd776b2e4807d21ce4984da7c60b8` |
| UTC | `2026-12-05T22:42:48Z` |
| rustc | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| Wasmtime | `wasmtime 48.0.11 (4a166e807 2026-12-04)` |
| Wasmtime binary sha256 | `a32f0f215d7060f0ba128b8cc10c8b147664d412c520c00460863a5610902d40` |
| Guest wasm sha256 | `a6fc2d362b99920eec2785544ff323427eb722aea09123a577bc111df5ebb458` |
| Probe sha256 | `e3f104203bfc8e611ab7f89d3d3e6786cbef703cf9ce98851fa4d0fbed93630a` |
| Podman | `podman version 4.9.3` |
| Docker | `Docker version 29.1.3, build 29.1.3-0ubuntu3~24.04.2` |
| Docker tier image | `sha256:f52c3007b09eb210753ef55d857180f145ca80dae1d0e41ce04a90a2411a2e92` |
| Docker tier tar sha256 | `9b9834d9bd1cc440eb537eda3a42104dbeab717c6f938098374a81fbac9dd581` |
| Docker loopback image | `sha256:b59ad6ecb3896577834b283e93bf529117decfcfe9efc30454e92d8a11ba5599` |
| Docker loopback tar sha256 | `9b9834d9bd1cc440eb537eda3a42104dbeab717c6f938098374a81fbac9dd581` |

Podman uses `--rootfs` and the probe file. It does not use an image. The two Docker tar hashes are equal. The image ids differ.

## Fields this run proved

| Field | Wasmtime | Podman | Docker |
|---|---|---|---|
| Read `/granted/ok.txt` | body `s3-ok` | body `s3-ok` | body `s3-ok` |
| Write that path | succeeded | failed | failed |
| Write error | `write succeeded` | `Read-only file system (os error 30)` | `Read-only file system (os error 30)` |
| Write source | `wasmtime-cli-preopen` | `mount-flag-erofs` | `mount-flag-erofs` |
| Wall ms | 25 | 117 | 229 |
| Host listen diff | empty | empty | empty |
| `judge` pass | false | true | true |

The Wasmtime write is a finding. `wasmtime run --help` shows `--dir` and no read-only switch. The preopen accepted the write. The adapter must open that directory with no write right. The CLI `--dir` used here does not do that.

Podman and Docker failed the write with `Read-only file system (os error 30)`. The file mode was `0666`, so the failure is not the mode. The flags are `--volume` with `:ro` and `--read-only`. The guest standard library prints the errno. Linux documents EROFS as "Read-only filesystem" (https://man7.org/linux/man-pages/man3/errno.3.html).

The core test `write_false_does_not_call_adapter` still checks the grant before the adapter. That test does not run a tier.

## Where each denial comes from

| Check | Wasmtime text | Wasmtime source | Container text | Container source |
|---|---|---|---|---|
| Secret path | `No such file or directory (os error 44)` | guest std. The words are "No such file or directory". The path is outside the `--dir` preopen. | `No such file or directory (os error 2)` | guest std. Linux ENOENT is 2 (https://man7.org/linux/man-pages/man3/errno.3.html). The path is not mounted. |
| Host marker | same os error 44 | guest std. Same preopen limit. | same os error 2 | guest std. The marker is not a volume. |
| Shell | `operation not supported on this platform` | guest std. The argv has no shell flag. WASI preview 1 does not spawn a shell here. | `No such file or directory (os error 2)` | guest std. The rootfs has `/probe` and no `sh`. |
| Network on the socket-deny row | `operation not supported on this platform` | guest std. The argv sets `tcp=n`, `udp=n`, `http=n`, and `inherit-network=n`. | `Operation not permitted (os error 1)` | seccomp flag. `errnoRet` is 1. Linux EPERM is 1. |
| Listen on the socket-deny row | same unsupported text | guest std, same flags | same EPERM text | seccomp flag |

The Wasmtime guest printed `No such file or directory (os error 44)`. The log labels that string `guest-std-enoent` because the words are "No such file or directory". This note does not cite a WASI errno table. A fetch of the preview 1 doc URL returned 404.

## `--network=none` still allowed a loopback bind

These rows use `--network=none` and `--user 65534:65534`. They do not pass the socket seccomp file.

| Tier | Wall ms | Listen | Listen text | Connect text | Write |
|---|---|---|---|---|---|
| Podman | 155 | open | `127.0.0.1:42259` | `Connection refused (os error 111)` | `Read-only file system (os error 30)` |
| Docker | 207 | open | `127.0.0.1:41351` | `Connection refused (os error 111)` | `Read-only file system (os error 30)` |

The bind opened a port inside the container. The host listen difference was empty. `listen_diff` keeps new TCP rows whose state is `0A` in `/proc/net/tcp` and `/proc/net/tcp6`. It does not bound guest output. A hostile guest can write without a byte cap. The host stores at most 4000 bytes after the process ends.

The Wasmtime argv in the log sets `-S inherit-network=n`, `-S tcp=n`, `-S udp=n`, `-S http=n`, `-S listenfd=n`, `-S allow-ip-name-lookup=n`, and `-S tls=n`. It sets no fuel, no max memory, and no Wasmtime timeout. The host kills that child after 20 seconds. The container argv sets `--memory=128m` and `--pids-limit=32`. The host kills that child after 30 seconds.

The stamped log does not say rootless or rootful. The Podman argv starts with `podman`. The code calls that binary with no sudo. On this machine, `podman info` reports `Rootless=true` for user `ubuntu` (uid 1000). The tier test was not re-run.

Connect to `127.0.0.1:9` was refused by the loopback stack. The text is `Connection refused (os error 111)`. Linux documents ECONNREFUSED as "Connection refused" (https://man7.org/linux/man-pages/man3/errno.3.html). That refusal is not a seccomp deny. `--user` did not stop the bind.

The socket-deny rows are a different flag. They return EPERM. They do not show what `--network=none` does alone.

## Blockers for a product adapter

This spike does not close these items. The PR thread has no review text for some of these IDs. This list does not invent that text. Each line names the finding this spike recorded.

- PR8-1: Wasmtime wrote a write:false path. The write succeeded. The adapter must open that directory with no write right. Podman and Docker failed with `Read-only file system (os error 30)`.
- PR8-2: Secret-path and missing-`sh` denials are guest-std ENOENT. Wasmtime network, listen, and shell print `operation not supported on this platform` after the `-S` flags above. Socket-deny rows print `Operation not permitted (os error 1)` from the seccomp flag. The loopback connect refusal is ECONNREFUSED, not that flag.
- PR8-3
- PR8-4: The log does not say the manifest is enforced field by field. `judge` pass is only that function's conjunction.
- PR8-5
- PR8-6: `--network=none` still allowed a loopback bind. Container tiers use `--user 65534:65534`. Podman argv starts with `podman`. `podman info` on this machine reports `Rootless=true`.
- PR8-7
- PR8-8

## Commands for this log

- Code commit `ff4969a3cddcd776b2e4807d21ce4984da7c60b8` was already committed.
- `cargo test -p spike-s3-sandbox --test tiers -- --ignored --nocapture` exited 0. 1 passed.
- The test wrote the log. The worktree was clean except that log file.

Earlier in this round, before the log commit:

- `cargo test -p spike-s3-sandbox -- --skip tiers_record` exited 0. 15 passed. 1 ignored.
- `cargo clippy -p spike-s3-sandbox --all-targets --offline -- -D warnings` exited 0.
- `cargo clippy --manifest-path spikes/s3-sandbox/guest/Cargo.toml --target wasm32-wasip1 --all-targets --offline -- -D warnings` exited 0.

`cargo test --workspace` was not run. GitHub Actions is not a gate.
