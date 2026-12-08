#!/bin/sh
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Supply checks. Call each tool by its absolute path. Do not put the tool directory on PATH.

set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
TOOLS="${1:?tool directory}"
AUDIT="$TOOLS/cargo-audit"
DENY="$TOOLS/cargo-deny"
LEAKS="$TOOLS/gitleaks"
LOG="spikes/s2b/logs"
OUT="$LOG/supply-check.log"
{
  echo "head_sha=$(git rev-parse HEAD)"
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >"$OUT"

run_to() {
  name="$1"
  shift
  echo "===== $name =====" | tee -a "$OUT"
  printf 'COMMAND:' | tee -a "$OUT"
  printf ' %s' "$@" | tee -a "$OUT"
  printf '\n' | tee -a "$OUT"
  set +e
  "$@" >"$LOG/$name.txt" 2>&1
  code=$?
  set -e
  echo "EXIT:$code" | tee -a "$LOG/$name.txt" "$OUT"
  if [ "$code" -ne 0 ]; then
    exit "$code"
  fi
}

run_to cargo-audit-workspace "$AUDIT" audit
(
  cd spikes/s2b
  set +e
  "$AUDIT" audit >"$ROOT/$LOG/cargo-audit-s2b.txt" 2>&1
  code=$?
  set -e
  echo "===== cargo-audit-s2b =====" | tee -a "$ROOT/$OUT"
  echo "COMMAND: $AUDIT audit" | tee -a "$ROOT/$OUT"
  echo "cwd: spikes/s2b" | tee -a "$ROOT/$OUT"
  echo "EXIT:$code" | tee -a "$ROOT/$LOG/cargo-audit-s2b.txt" "$ROOT/$OUT"
  exit "$code"
)
run_to cargo-deny-workspace "$DENY" check advisories licenses sources
(
  cd spikes/s2b
  set +e
  "$DENY" check advisories licenses sources >"$ROOT/$LOG/cargo-deny-s2b.txt" 2>&1
  code=$?
  set -e
  echo "===== cargo-deny-s2b =====" | tee -a "$ROOT/$OUT"
  echo "COMMAND: $DENY check advisories licenses sources" | tee -a "$ROOT/$OUT"
  echo "cwd: spikes/s2b" | tee -a "$ROOT/$OUT"
  echo "EXIT:$code" | tee -a "$ROOT/$LOG/cargo-deny-s2b.txt" "$ROOT/$OUT"
  exit "$code"
)
# The old range base is archived history, not public.
run_to gitleaks-range "$LEAKS" detect --source . --redact --log-opts="f86f94202be4fdf4d6ef1f6b6e100532a2c79f90..HEAD"
echo "supply-check done" | tee -a "$OUT"
