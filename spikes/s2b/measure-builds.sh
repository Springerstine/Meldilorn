#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Measure spike S2b. A new target directory is a cold build.
# The crates.io cache is already warm. This script does not clear it.
# A failed download, checksum, or tar extract stops the script before wasm-bindgen runs.

set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
LOG="spikes/s2b/logs"
mkdir -p "$LOG"
BINDGEN_TMP=""
BAD_SUMS=""
cleanup_mktemp() {
  local path="${BINDGEN_TMP-}"
  local bad="${BAD_SUMS-}"
  if [[ -n "$path" && -d "$path" ]]; then
    rm -rf -- "$path"
  fi
  if [[ -n "$bad" && -f "$bad" ]]; then
    rm -f -- "$bad"
  fi
  {
    if [[ -n "$path" ]]; then
      echo "bindgen_tmp=$path"
      if [[ -d "$path" ]]; then
        echo "bindgen_tmp_gone=0"
      else
        echo "bindgen_tmp_gone=1"
      fi
    fi
    if [[ -n "$bad" ]]; then
      echo "bad_sums=$bad"
      if [[ -f "$bad" ]]; then
        echo "bad_sums_gone=0"
      else
        echo "bad_sums_gone=1"
      fi
    fi
  } | tee -a "$LOG/mktemp-cleanup.txt"
}
trap cleanup_mktemp EXIT

export CARGO_BUILD_JOBS=2

dirty="$(git status --porcelain)"
{
  echo "head_sha=$(git rev-parse HEAD)"
  if [[ -n "$dirty" ]]; then
    echo "dirty_tree"
    printf '%s\n' "$dirty"
  else
    echo "clean_tree=1"
  fi
} | tee "$LOG/measure-builds-clean.txt"
if [[ -n "$dirty" ]]; then
  exit 1
fi

if [ ! -x /usr/bin/time ]; then
  echo "missing /usr/bin/time" >&2
  exit 1
fi

# Download wasm-bindgen into a private directory. Do not put that directory on PATH.
# The sums file lists a bare file name. Check it from inside the download directory.
fetch_wasm_bindgen() {
  work="$1"
  sums="$2"
  file="wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz"
  url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.130/$file"
  curl -fsSL -o "$work/$file" "$url" || exit 1
  (
    cd "$work" || exit 1
    sha256sum -c "$sums" >&2 || exit 1
  ) || exit 1
  tar -xzf "$work/$file" -C "$work" || exit 1
  bin="$work/wasm-bindgen-0.2.130-x86_64-unknown-linux-musl/wasm-bindgen"
  if [[ ! -x "$bin" ]]; then
    echo "wasm-bindgen binary missing after tar" >&2
    exit 1
  fi
  printf '%s\n' "$bin"
}

if [[ "${1-}" == "--sha-mismatch" ]]; then
  BINDGEN_TMP="$(mktemp -d)"
  chmod 700 "$BINDGEN_TMP" || exit 1
  BAD_SUMS="$(mktemp)"
  printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" "wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz" >"$BAD_SUMS"
  echo "forced_sha_mismatch=1"
  echo "bindgen_tmp=$BINDGEN_TMP"
  echo "bad_sums=$BAD_SUMS"
  echo "sums_file_uses_bare_name=wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz"
  set +e
  bin="$(fetch_wasm_bindgen "$BINDGEN_TMP" "$BAD_SUMS")"
  code=$?
  set -e
  echo "EXIT:$code"
  if [[ -n "$bin" ]]; then
    echo "FAIL: binary path was printed"
    exit 1
  fi
  if [[ "$code" -eq 0 ]]; then
    echo "FAIL: mismatch returned 0"
    exit 1
  fi
  echo "binary_not_run"
  exit "$code"
fi

add_probe() {
  printf '\n// s2b incremental probe\n' >> "$1"
}

drop_probe() {
  python3 - "$1" <<'PY'
import pathlib
import sys
path = pathlib.Path(sys.argv[1])
text = path.read_text()
marker = "\n// s2b incremental probe\n"
if not text.endswith(marker):
    raise SystemExit("missing incremental probe marker")
path.write_text(text[: -len(marker)])
PY
}

header() {
  printf '\n===== %s =====\n' "$1" | tee -a "$LOG/session.log"
}

run() {
  name="$1"
  shift
  header "$name"
  printf 'COMMAND:' | tee "$LOG/$name.cmd"
  printf ' %s' "$@" | tee -a "$LOG/$name.cmd"
  printf '\nCARGO_BUILD_JOBS=%s\n' "$CARGO_BUILD_JOBS" | tee -a "$LOG/$name.cmd"
  set +e
  /usr/bin/time -v -o "$LOG/$name.time" "$@" >"$LOG/$name.out" 2>&1
  code=$?
  set -e
  printf 'EXIT:%s\n' "$code" | tee -a "$LOG/$name.out" "$LOG/session.log"
  return 0
}

{
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  rustc -vV
  cargo -vV
  echo "nproc=$(nproc)"
  free -h
  echo "DISPLAY=${DISPLAY-unset}"
  wasm-opt --version || true
} >"$LOG/environment.txt" 2>&1

BINDGEN_TMP="$(mktemp -d)"
chmod 700 "$BINDGEN_TMP" || exit 1
echo "bindgen_tmp=$BINDGEN_TMP" | tee -a "$LOG/mktemp-cleanup.txt"
WASM_BINDGEN="$(fetch_wasm_bindgen "$BINDGEN_TMP" "$ROOT/spikes/s2b/sha256sums.txt")"
"$WASM_BINDGEN" --version >"$LOG/wasm-bindgen-version.txt" 2>&1

run dioxus-desktop-gate cargo check --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-dioxus --features desktop --target wasm32-unknown-unknown
run dioxus-desktop-glib-tree cargo tree -p spike-s2-dioxus --features desktop -i glib

{
  echo "leptos graph"
  wc -l spikes/s2b/leptos-app/src/graph.rs
  echo "leptos diff"
  wc -l spikes/s2b/leptos-app/src/diff.rs
  echo "dioxus graph"
  wc -l spikes/s2b/dioxus-app/src/graph.rs
  echo "dioxus diff"
  wc -l spikes/s2b/dioxus-app/src/diff.rs
  echo "shared fixtures"
  wc -l spikes/s2b/fixtures/src/lib.rs
} >"$LOG/loc.txt"

LEPTOS_TARGET="spikes/s2b/.targets/leptos"
rm -rf "$LEPTOS_TARGET"
export CARGO_TARGET_DIR="$LEPTOS_TARGET"
run leptos-cold cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-leptos --release --target wasm32-unknown-unknown
add_probe spikes/s2b/leptos-app/src/graph.rs
run leptos-incremental cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-leptos --release --target wasm32-unknown-unknown
drop_probe spikes/s2b/leptos-app/src/graph.rs
run leptos-restore cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-leptos --release --target wasm32-unknown-unknown

LEPTOS_WASM="$LEPTOS_TARGET/wasm32-unknown-unknown/release/spike-s2b-leptos.wasm"
LEPTOS_DIST="spikes/s2b/leptos-app/dist"
rm -rf "$LEPTOS_DIST"
mkdir -p "$LEPTOS_DIST"
cp spikes/s2b/leptos-app/index.html "$LEPTOS_DIST/index.html"
cp spikes/s2b/assets/app.css "$LEPTOS_DIST/app.css"
run leptos-bindgen "$WASM_BINDGEN" --target web --out-dir "$LEPTOS_DIST" "$LEPTOS_WASM"
cp "$LEPTOS_DIST/spike-s2b-leptos_bg.wasm" "$LEPTOS_DIST/spike-s2b-leptos_bg.raw.wasm"
run leptos-wasm-opt wasm-opt -Oz "$LEPTOS_DIST/spike-s2b-leptos_bg.raw.wasm" -o "$LEPTOS_DIST/spike-s2b-leptos_bg.opt.wasm"
{
  echo "cargo_wasm_bytes=$(stat -c %s "$LEPTOS_WASM")"
  echo "bindgen_raw_bytes=$(stat -c %s "$LEPTOS_DIST/spike-s2b-leptos_bg.raw.wasm")"
  echo "served_bindgen_bytes=$(stat -c %s "$LEPTOS_DIST/spike-s2b-leptos_bg.wasm")"
  echo "wasm_opt_bytes=$(stat -c %s "$LEPTOS_DIST/spike-s2b-leptos_bg.opt.wasm" 2>/dev/null || echo missing)"
  du -b "$LEPTOS_DIST"/*
  echo "dist_total_bytes=$(du -bc "$LEPTOS_DIST" | awk '/total$/ {print $1}')"
} >"$LOG/leptos-sizes.txt"

DIOXUS_TARGET="spikes/s2b/.targets/dioxus"
rm -rf "$DIOXUS_TARGET"
export CARGO_TARGET_DIR="$DIOXUS_TARGET"
run dioxus-web-cold cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-dioxus --features web --release --target wasm32-unknown-unknown
add_probe spikes/s2b/dioxus-app/src/graph.rs
run dioxus-web-incremental cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-dioxus --features web --release --target wasm32-unknown-unknown
drop_probe spikes/s2b/dioxus-app/src/graph.rs
run dioxus-web-restore cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-dioxus --features web --release --target wasm32-unknown-unknown

DIOXUS_WASM="$DIOXUS_TARGET/wasm32-unknown-unknown/release/spike-s2b-dioxus.wasm"
DIOXUS_DIST="spikes/s2b/dioxus-app/dist"
rm -rf "$DIOXUS_DIST"
mkdir -p "$DIOXUS_DIST"
cp spikes/s2b/dioxus-app/index.html "$DIOXUS_DIST/index.html"
cp spikes/s2b/assets/app.css "$DIOXUS_DIST/app.css"
run dioxus-bindgen "$WASM_BINDGEN" --target web --out-dir "$DIOXUS_DIST" "$DIOXUS_WASM"
cp "$DIOXUS_DIST/spike-s2b-dioxus_bg.wasm" "$DIOXUS_DIST/spike-s2b-dioxus_bg.raw.wasm"
run dioxus-wasm-opt wasm-opt -Oz "$DIOXUS_DIST/spike-s2b-dioxus_bg.raw.wasm" -o "$DIOXUS_DIST/spike-s2b-dioxus_bg.opt.wasm"
{
  echo "label=Dioxus web/wasm substitute. Not the desktop renderer."
  echo "cargo_wasm_bytes=$(stat -c %s "$DIOXUS_WASM")"
  echo "bindgen_raw_bytes=$(stat -c %s "$DIOXUS_DIST/spike-s2b-dioxus_bg.raw.wasm")"
  echo "served_bindgen_bytes=$(stat -c %s "$DIOXUS_DIST/spike-s2b-dioxus_bg.wasm")"
  echo "wasm_opt_bytes=$(stat -c %s "$DIOXUS_DIST/spike-s2b-dioxus_bg.opt.wasm" 2>/dev/null || echo missing)"
  du -b "$DIOXUS_DIST"/*
  echo "dist_total_bytes=$(du -bc "$DIOXUS_DIST" | awk '/total$/ {print $1}')"
} >"$LOG/dioxus-web-sizes.txt"

unset CARGO_TARGET_DIR
TAURI_DIR="spikes/s2b/tauri-shell"
rm -rf "$TAURI_DIR/target"
run tauri-cold cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-tauri --features shell --release
add_probe "$TAURI_DIR/src/main.rs"
run tauri-incremental cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-tauri --features shell --release
drop_probe "$TAURI_DIR/src/main.rs"
run tauri-restore cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-tauri --features shell --release
{
  bin="$TAURI_DIR/target/release/spike-s2b-tauri"
  if [ -f "$bin" ]; then
    echo "release_binary_bytes=$(stat -c %s "$bin")"
    echo "path=$bin"
  else
    echo "release_binary_missing"
  fi
} >"$LOG/tauri-sizes.txt"

if [ -x "$TAURI_DIR/target/release/spike-s2b-tauri" ]; then
  header tauri-launch
  "$TAURI_DIR/target/release/spike-s2b-tauri" >"$LOG/tauri-launch.out" 2>&1 &
  pid=$!
  sleep 3
  if [ -r "/proc/$pid/status" ]; then
    cat "/proc/$pid/status" >"$LOG/tauri-launch.status"
    echo "still_running pid=$pid" >>"$LOG/tauri-launch.out"
  else
    echo "process_exited pid=$pid" >>"$LOG/tauri-launch.out"
    wait "$pid"
    echo "EXIT:$?" >>"$LOG/tauri-launch.out"
  fi
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
fi

run npm-ci npm ci --ignore-scripts --prefix spikes/s2b/tools
run browser-leptos node spikes/s2b/tools/measure.mjs "$LEPTOS_DIST" "$LOG/browser-leptos.json"
run browser-dioxus-web node spikes/s2b/tools/measure.mjs "$DIOXUS_DIST" "$LOG/browser-dioxus-web.json"

echo "measure-builds done" | tee -a "$LOG/session.log"
