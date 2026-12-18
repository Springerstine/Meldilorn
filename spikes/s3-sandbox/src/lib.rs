// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Spike S3 sandbox sketch.
//! The core checks a grant before it calls `SandboxPort`.
//! Wasmtime, Podman, and Docker use one manifest.
//! This crate does not ship a product adapter.

mod container;
mod core;
mod jsonrpc;
mod listen;
mod manifest;
mod port;
mod process;
mod report;
mod wasm;

pub use container::{
    container_argv, deny_network_syscalls, run_docker_network_none, run_docker_tier,
    run_podman_network_none, run_podman_tier, CONTAINER_USER,
};
pub use core::{Approval, Core, CoreDeny, CoreError, Grant};
pub use jsonrpc::{denial_source, parse_probe_response, probe_request, ProbeView};
pub use listen::{listen_diff, listening_set};
pub use manifest::{fixture_manifest, load_manifest, normalize_path, Manifest, FIXTURE_JSON};
pub use port::{SandboxPort, SpyPort};
pub use process::vet_no_listen;
pub use report::TierReport;
pub use wasm::{run_wasm_tier, wasmtime_argv};
