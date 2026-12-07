#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Check the record server. This script writes a raw log. Do not edit it after the run.

set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
LOG="spikes/s2b/logs"
mkdir -p "$LOG"
OUT="$LOG/record-server-checks.log"
SAMPLES="$LOG/record-server-checks.jsonl"
: >"$OUT"
rm -f "$SAMPLES"

python3 spikes/s2b/tools/record-server.py "$SAMPLES" >"$LOG/record-server-checks.server.out" 2>&1 &
PID=$!
cleanup() {
  kill "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
}
trap cleanup EXIT
sleep 0.2

post() {
  name="$1"
  shift
  echo "===== $name =====" | tee -a "$OUT"
  printf 'COMMAND:' | tee -a "$OUT"
  printf ' %s' "$@" | tee -a "$OUT"
  printf '\n' | tee -a "$OUT"
  set +e
  "$@" >"$LOG/record-server-$name.txt" 2>&1
  code=$?
  set -e
  echo "curl_exit:$code" | tee -a "$LOG/record-server-$name.txt" "$OUT"
}

post reject-star \
  curl -sS -D - -o /dev/null \
  -H "Origin: https://evil.example" \
  -H "Content-Type: application/json" \
  --data '{"page":"leptos"}' \
  http://127.0.0.1:9741/record
post reject-text \
  curl -sS -D - -o /dev/null \
  -H "Origin: tauri://localhost" \
  -H "Content-Type: text/plain" \
  --data 'not-json' \
  http://127.0.0.1:9741/record
large="$(mktemp)"
python3 -c 'import os,sys; open(sys.argv[1],"w").write("{\"pad\":\"" + ("x"*9000) + "\"}")' "$large"
post reject-large \
  curl -sS -D - -o /dev/null \
  -H "Origin: tauri://localhost" \
  -H "Content-Type: application/json" \
  --data-binary @"$large" \
  http://127.0.0.1:9741/record
rm -f "$large"
post allow-tauri \
  curl -sS -D - -o /dev/null \
  -H "Origin: tauri://localhost" \
  -H "Content-Type: application/json" \
  --data '{"page":"check"}' \
  http://127.0.0.1:9741/record

echo "===== saved-body =====" | tee -a "$OUT"
cat "$SAMPLES" | tee -a "$OUT"
echo "record-server-checks done" | tee -a "$OUT"
