# Contributing

The owner accepts collaborators.

Send each change as a pull request. The owner reviews the pull request.

Read [docs/README.md](docs/README.md) section 4 for the change workflow. A feature or a module contract uses a change folder. A real decision needs an ADR in `docs/decisions/`.

Do not put secrets, tokens, or key material in a file or a commit.

## Build and test

Use Rust 1.100.1. `rust-toolchain.toml` pins that version.

This repo has four Cargo workspaces:

- The repo root.
- `app/`.
- `spikes/s2b`.
- `spikes/s3-sandbox/guest`.

Each workspace has its own lockfile.

From the repo root, build and test the root workspace:

```sh
cargo build --locked --workspace
cargo test --locked --workspace
```

From `app/`, build and test that workspace:

```sh
cd app
cargo build --locked --workspace
cargo test --locked --workspace
```

You can also name the app manifest from the repo root:

```sh
cargo build --locked --manifest-path app/Cargo.toml --workspace
cargo test --locked --manifest-path app/Cargo.toml --workspace
```

The default `meldi-shell` build does not link WebKit. The `shell` feature does.

If a C++ build cannot find a header, set `CC=gcc` and `CXX=g++`.

## Local checks

Run these checks on your machine. Do not wait for GitHub CI.

Run the test command in the repo root and in `app/`:

```sh
cargo test --locked --workspace
```

Run the format check in the workspace you changed:

```sh
cargo fmt --all -- --check
```

Run Clippy on the host. Deny warnings:

```sh
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Run Clippy for the page crate on `wasm32-unknown-unknown`. Deny warnings. Use the app workspace:

```sh
cargo clippy --locked -p meldi-ui --target wasm32-unknown-unknown --manifest-path app/Cargo.toml -- -D warnings
```

Scan the commits you will push. The script needs the repo root and a base revision:

```sh
app/ci/run-gitleaks.sh . main
```

Check the license allow list. Run this in the repo root, in `app/`, and in `spikes/s2b`:

```sh
cargo deny check
```

## License

Meldilorn is dual licensed. The SPDX expression is `Apache-2.0 OR MIT`.

- [LICENSE-APACHE](LICENSE-APACHE)
- [LICENSE-MIT](LICENSE-MIT)

## Report a vulnerability

Report a vulnerability through a GitHub private security advisory:

<https://github.com/Springerstine/Meldilorn/security/advisories/new>

Do not open a public issue for a vulnerability. Read [SECURITY.md](SECURITY.md).

## Modules

Read the module docs that exist:

- [docs/design/module-architecture.md](docs/design/module-architecture.md)
- [docs/decisions/0001-module-plugin-boundary.md](docs/decisions/0001-module-plugin-boundary.md)
- [docs/decisions/0005-third-party-module-sandboxing.md](docs/decisions/0005-third-party-module-sandboxing.md)
- [docs/decisions/0016-module-protocol-and-schemas.md](docs/decisions/0016-module-protocol-and-schemas.md)

R-MOD-5 is met for the in-process transport only. The protocol slice is not built.

A module developer can use the kit from `meldi-core`. Add a path dependency or a git dependency. Turn on feature `testkit`. Write a `ContractSubject`. Call `run_contract_suite` in a `#[test]`. Run `cargo test`.

```sh
cargo test -p meldi-core --features testkit --manifest-path app/Cargo.toml
```
