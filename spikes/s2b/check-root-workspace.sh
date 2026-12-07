#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Root workspace after spike S2b moved to its own workspace.
# This script writes raw logs. Do not edit them after the run.

set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
LOG="spikes/s2b/logs"
mkdir -p "$LOG"
OUT="$LOG/root-workspace.log"
: >"$OUT"
export CARGO_BUILD_JOBS=2
export CC="${CC:-gcc}"
export CXX="${CXX:-g++}"
unset CARGO_TARGET_DIR

{
  echo "head_sha=$(git rev-parse HEAD)"
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "CC=$CC"
  echo "CXX=$CXX"
  echo "CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"
} >>"$OUT"

echo "===== root-lock-grep =====" | tee -a "$OUT"
echo "COMMAND: grep -n spike-s2b Cargo.lock" | tee -a "$OUT"
set +e
grep -n "spike-s2b" Cargo.lock >"$LOG/root-lock-s2b-grep.txt" 2>&1
code=$?
set -e
echo "EXIT:$code" | tee -a "$LOG/root-lock-s2b-grep.txt" "$OUT"

run() {
  name="$1"
  shift
  echo "===== $name =====" | tee -a "$OUT"
  printf 'COMMAND:' | tee -a "$OUT"
  printf ' %s' "$@" | tee -a "$OUT"
  printf '\n' | tee -a "$OUT"
  set +e
  /usr/bin/time -v -o "$LOG/$name.time" "$@" >"$LOG/$name.out" 2>&1
  code=$?
  set -e
  echo "EXIT:$code" | tee -a "$LOG/$name.out" "$OUT"
  if [ "$code" -ne 0 ]; then
    exit "$code"
  fi
}

run root-build cargo build --workspace
run root-test cargo test --workspace
run root-clippy cargo clippy --workspace --all-targets -- -D warnings
echo "root-workspace done" | tee -a "$OUT"
