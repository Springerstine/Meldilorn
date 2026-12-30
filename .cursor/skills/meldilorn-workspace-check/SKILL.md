---
name: meldilorn-workspace-check
description: Use when you build, test, or review Meldilorn. Check both main Cargo workspaces, forbid(unsafe_code), publish = false, Lean verdicts, and offline_only.
---

# Meldilorn workspace check

## When to use

- Use this skill before you open or update a Meldilorn pull request.
- Use it when a change touches a Cargo workspace, a crate lint, a proof verdict, or `offline_only`.

## Workspaces

This repo has four Cargo workspaces. Read `CONTRIBUTING.md` and the `Cargo.toml` files.

- Root workspace: `Cargo.toml`. It excludes `app/` and `spikes/s2b`.
- Product workspace: `app/Cargo.toml`. Members include `meldi-sandbox`.
- Spike workspace: `spikes/s2b/Cargo.toml`.
- Guest workspace: `spikes/s3-sandbox/guest/Cargo.toml`.

`meldi-sandbox` is a crate in `app/`. It is not its own workspace. The crate holds Podman and Docker adapters.

Use Rust 1.100.1 from `rust-toolchain.toml`.

## Build and test

Run the root workspace from the repo root:

```sh
cargo build --locked --workspace
cargo test --locked --workspace
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Run the app workspace from the repo root:

```sh
cargo build --locked --manifest-path app/Cargo.toml --workspace
cargo test --locked --manifest-path app/Cargo.toml --workspace
cargo clippy --locked --workspace --all-targets --manifest-path app/Cargo.toml -- -D warnings
cargo clippy --locked -p meldi-ui --target wasm32-unknown-unknown --manifest-path app/Cargo.toml -- -D warnings
```

From `app/`, you can also run `cargo build --locked --workspace` and `cargo test --locked --workspace`. Then run `cargo fmt --all -- --check` in that workspace.

If a C++ build cannot find a header, set `CC=gcc` and `CXX=g++`.

The default `meldi-shell` build does not link WebKit. Do not claim a `shell` feature build unless you ran it.

Run the secret scan when the script can run:

```sh
app/ci/run-gitleaks.sh . main
```

Run `cargo deny` in each workspace when `cargo-deny` is present. See `CONTRIBUTING.md`.

Do not wait for GitHub CI. Never weaken a test. Never delete a test.

## Lint and publish flags

- Confirm each project crate keeps `#![forbid(unsafe_code)]`.
- Confirm workspace `Cargo.toml` files keep `publish = false`.
- Confirm member crates keep `publish.workspace = true` where the workspace sets `publish = false`.
- Do not remove these flags.

## Lean and comparator verdicts

- `app/meldi-math` writes one Lean file and runs `lake env lean`. There is no REPL.
- ADR-0024 says only a Lean-checked result counts as proved. Model text is untrusted.
- ADR-0024 recommends `comparator` with `--paranoid` for a result that the owner will publish or rely on.
- `app/meldi-math/src/serve.rs` returns `NOT PROVED` on the current stdio path. Tests assert that the reply does not contain `"PROVED"`.
- `app/meldi-math/image/NOT-FETCHED.md` says this tree has no Lean toolchain pin and no Mathlib commit.
- Never claim PROVED unless you independently verified the Lean or comparator check.
- If you did not run that check, report NOT PROVED or not run.

## offline_only

- Keep `offline_only` fail-closed.
- An offline-only profile refuses a hosted call.
- Rollback keeps `offline_only` on. Read `ProfileStore::rollback` in `app/meldi-core/src/profile/store.rs`.
- Do not turn `offline_only` off on rollback, copy, or save.

## Rules

- Report each command and its result.
- Put the tested commit SHA in the report.
- If a check fails, do not claim that the work is done.
