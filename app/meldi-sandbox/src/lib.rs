// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Podman and Docker adapters for `SandboxPort`.
//! ADR-0008 ships both runtimes. ADR-0020 puts adapters in their own crate.
//! The core checks the permission list and the owner approval first.
//! This crate builds argv, starts a local digest-pinned image, and holds runtime state.
//! It does not pull from a registry. Argv uses `--pull=never`.

mod argv;
mod docker;
mod podman;

pub use argv::module_run_argv;
pub use docker::DockerAdapter;
pub use podman::PodmanAdapter;
