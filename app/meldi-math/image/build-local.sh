#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Build a local math-module rootfs. Do not pull a registry image.
# Do not fetch Lean or Mathlib. Check-time network stays off.
set -euo pipefail

if [[ "${1:-}" == "--fetch" ]]; then
  echo "refusing fetch: GitHub did not complete TLS 1.3 with X25519MLKEM768" >&2
  exit 1
fi

echo "no Lean pin obtained; image build stays closed"
exit 1
