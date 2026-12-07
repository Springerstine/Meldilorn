#!/bin/sh
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Build the guest and the static probe, then run the tier test.
# Set S3_WASMTIME to the Wasmtime binary. This script does not download it.
set -eu
if [ -z "${S3_WASMTIME:-}" ]; then
  echo "Set S3_WASMTIME to the Wasmtime binary." >&2
  exit 1
fi
ROOT=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
cargo build --manifest-path spikes/s3-sandbox/guest/Cargo.toml --target wasm32-wasip1 --release
cargo build -p spike-s3-sandbox --release --target x86_64-unknown-linux-musl --bin s3-probe
export S3_GUEST_WASM="$ROOT/spikes/s3-sandbox/guest/target/wasm32-wasip1/release/spike-s3-guest.wasm"
export S3_PROBE="$ROOT/target/x86_64-unknown-linux-musl/release/s3-probe"
mkdir -p "$ROOT/spikes/s3-sandbox/logs"
export S3_RESULTS_PATH="$ROOT/spikes/s3-sandbox/logs/tier-results.json"
cargo test -p spike-s3-sandbox --test tiers -- --ignored --nocapture
