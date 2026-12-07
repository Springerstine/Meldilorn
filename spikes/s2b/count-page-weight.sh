#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Sum wasm, glue js, and snippet js already in the dist folders.
# This script does not rebuild and does not time a page.

set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
LOG="spikes/s2b/logs"
mkdir -p "$LOG"
OUT="$LOG/page-weight-snippets.txt"
{
  echo "head_sha=$(git rev-parse HEAD)"
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "note=stats the dist folders on disk. Does not rebuild."
} >"$OUT"

weight_one() {
  label="$1"
  dist="$2"
  stem="$3"
  expected_wasm="$4"
  echo "===== $label =====" | tee -a "$OUT"
  wasm="$dist/${stem}_bg.wasm"
  glue="$dist/${stem}.js"
  wasm_bytes="$(stat -c %s "$wasm")"
  glue_bytes="$(stat -c %s "$glue")"
  echo "wasm_file=${stem}_bg.wasm" | tee -a "$OUT"
  echo "wasm_bytes=$wasm_bytes" | tee -a "$OUT"
  echo "expected_wasm_bytes=$expected_wasm" | tee -a "$OUT"
  if [[ "$wasm_bytes" -ne "$expected_wasm" ]]; then
    echo "EXIT:1 wasm_bytes_differ_from_size_log" | tee -a "$OUT"
    exit 1
  fi
  echo "glue_js_file=${stem}.js" | tee -a "$OUT"
  echo "glue_js_bytes=$glue_bytes" | tee -a "$OUT"
  snippet_bytes=0
  snippet_files=0
  if [[ -d "$dist/snippets" ]]; then
    while IFS= read -r file; do
      size="$(stat -c %s "$file")"
      rel="${file#"$dist/"}"
      echo "snippet_file=$rel bytes=$size" | tee -a "$OUT"
      snippet_bytes=$((snippet_bytes + size))
      snippet_files=$((snippet_files + 1))
    done < <(find "$dist/snippets" -type f -name '*.js' | sort)
  fi
  echo "snippet_js_files=$snippet_files" | tee -a "$OUT"
  echo "snippet_js_bytes=$snippet_bytes" | tee -a "$OUT"
  echo "page_weight_wasm_plus_js=$((wasm_bytes + glue_bytes + snippet_bytes))" | tee -a "$OUT"
}

weight_one leptos spikes/s2b/leptos-app/dist spike-s2b-leptos 714519
weight_one dioxus-web spikes/s2b/dioxus-app/dist spike-s2b-dioxus 861436
echo "EXIT:0" | tee -a "$OUT"
