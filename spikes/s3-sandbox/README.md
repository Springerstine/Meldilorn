# Spike S3 sandbox sketch

This crate is a spike. It is a member of the root spike workspace. It is not a product adapter. It does not live in `app/`.

The core checks a grant against one manifest fixture. The check runs before `SandboxPort`. The tiers then run that fixture. The log records each tested field. Wasmtime CLI `--dir` is read-write, so a write of the write:false path succeeded. Podman and Docker returned EROFS for that write. Secret-path and missing-`sh` denials are guest-std ENOENT. `--network=none` still allowed a loopback bind. Each tier sends one JSON-RPC 2.0 request on stdin and reads one response on stdout. The child does not open a host listen port. ADR-0016 records the product protocol and leaves the product code for a later slice. This spike only records the round trip.

## Run

Set `S3_WASMTIME` to a Wasmtime binary. The recorded run used Wasmtime 48.0.11 from https://github.com/bytecodealliance/wasmtime/releases/tag/v48.0.11.

The guest target is `wasm32-wasip1`. The probe target is `x86_64-unknown-linux-musl`. Those targets are not in `rust-toolchain.toml`.

```sh
rustup target add wasm32-wasip1 x86_64-unknown-linux-musl
export S3_WASMTIME=/path/to/wasmtime
sh spikes/s3-sandbox/run-tiers.sh
```

Unit tests do not need those binaries:

```sh
cargo test -p spike-s3-sandbox -- --skip tiers_record
```

Podman and Docker need a local engine. The container tier reads `/usr/share/containers/seccomp.json` and denies socket calls. The recorded package is `golang-github-containers-common` 0.57.4+ds1-2ubuntu0.2. The run flags include `--network=none`. They do not include `--publish` or `-p`.

The result is `docs/changes/spike-s3-sandbox/result.md`.
