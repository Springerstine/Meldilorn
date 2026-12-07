#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# One Tauri release shell loads A, C, A, C, A, C.
# Each load drops its first loop, then records 10 runs.
# Chrome --no-sandbox in measure.mjs is for local headless pages only.
# This script does not copy temp files into the repo.
# This script writes raw logs. Do not edit them after the run.
# A failed download, checksum, or tar extract stops the script before wasm-bindgen runs.

set -euo pipefail
ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
LOG="spikes/s2b/logs"
mkdir -p "$LOG"
OUT="$LOG/measure-shell.log"
BINDGEN_TMP=""
APP_PID=""
cleanup() {
  local path="${BINDGEN_TMP-}"
  if [[ -n "${APP_PID}" ]]; then
    kill "$APP_PID" 2>/dev/null || true
  fi
  if [[ -n "$path" && -d "$path" ]]; then
    rm -rf -- "$path"
  fi
  if [[ -n "$path" ]]; then
    if [[ -d "$path" ]]; then
      echo "bindgen_tmp_gone=0 path=$path" | tee -a "$OUT"
    else
      echo "bindgen_tmp_gone=1 path=$path" | tee -a "$OUT"
    fi
  fi
}
trap cleanup EXIT

dirty="$(git status --porcelain)"
if [[ -n "$dirty" ]]; then
  echo "dirty_tree" >&2
  printf '%s\n' "$dirty" >&2
  exit 1
fi
: >"$OUT"
echo "clean_tree=1" | tee -a "$OUT"

if [ ! -x /usr/bin/time ]; then
  echo "missing /usr/bin/time" | tee -a "$OUT"
  exit 1
fi

HEAD_SHA="$(git rev-parse HEAD)"
{
  echo "head_sha=$HEAD_SHA"
  echo "date_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  rustc -vV
  echo "CARGO_BUILD_JOBS=2"
} >>"$OUT"
export CARGO_BUILD_JOBS=2
export SPIKE_HEAD="$HEAD_SHA"

step() {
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
  if [[ "$code" -ne 0 ]]; then
    exit "$code"
  fi
}

step_allow_fail() {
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
}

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

BINDGEN_TMP="$(mktemp -d)"
chmod 700 "$BINDGEN_TMP" || exit 1
echo "bindgen_tmp=$BINDGEN_TMP" | tee -a "$OUT"
WASM_BINDGEN="$(fetch_wasm_bindgen "$BINDGEN_TMP" "$ROOT/spikes/s2b/sha256sums.txt")"
"$WASM_BINDGEN" --version | tee -a "$OUT"

step npm-ci npm ci --ignore-scripts --prefix spikes/s2b/tools

export CARGO_TARGET_DIR="spikes/s2b/.targets/leptos"
step leptos-release cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-leptos --release --target wasm32-unknown-unknown
unset CARGO_TARGET_DIR
export CARGO_TARGET_DIR="spikes/s2b/.targets/dioxus"
step dioxus-release cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-dioxus --features web --release --target wasm32-unknown-unknown
unset CARGO_TARGET_DIR

pack() {
  label="$1"
  wasm="$2"
  dist="$3"
  html="$4"
  stem="$5"
  rm -rf "$dist"
  mkdir -p "$dist"
  cp "$html" "$dist/index.html"
  cp spikes/s2b/assets/app.css "$dist/app.css"
  step "${label}-bindgen" "$WASM_BINDGEN" --target web --out-dir "$dist" "$wasm"
  cp "$dist/${stem}_bg.wasm" "$dist/${stem}_bg.raw.wasm"
  step_allow_fail "${label}-wasm-opt" wasm-opt -Oz "$dist/${stem}_bg.raw.wasm" -o "$dist/${stem}_bg.opt.wasm"
  {
    wasm_bytes="$(stat -c %s "$dist/${stem}_bg.wasm")"
    js_bytes="$(stat -c %s "$dist/${stem}.js")"
    echo "wasm_file=${stem}_bg.wasm"
    echo "js_file=${stem}.js"
    echo "cargo_wasm_bytes=$(stat -c %s "$wasm")"
    echo "served_bindgen_bytes=$wasm_bytes"
    echo "js_bytes=$js_bytes"
    snippet_bytes=0
    snippet_files=0
    if [[ -d "$dist/snippets" ]]; then
      while IFS= read -r file; do
        size="$(stat -c %s "$file")"
        echo "snippet_file=${file#"$dist/"} bytes=$size"
        snippet_bytes=$((snippet_bytes + size))
        snippet_files=$((snippet_files + 1))
      done < <(find "$dist/snippets" -type f -name '*.js' | sort)
    fi
    echo "snippet_js_files=$snippet_files"
    echo "snippet_js_bytes=$snippet_bytes"
    echo "page_weight_wasm_plus_js=$((wasm_bytes + js_bytes + snippet_bytes))"
    if [[ -f "$dist/${stem}_bg.opt.wasm" ]]; then
      echo "wasm_opt_bytes=$(stat -c %s "$dist/${stem}_bg.opt.wasm")"
    else
      echo "wasm_opt_bytes=missing"
    fi
  } >"$LOG/${label}-sizes.txt"
}

pack leptos \
  "spikes/s2b/.targets/leptos/wasm32-unknown-unknown/release/spike-s2b-leptos.wasm" \
  "spikes/s2b/leptos-app/dist" \
  "spikes/s2b/leptos-app/index.html" \
  "spike-s2b-leptos"
pack dioxus-web \
  "spikes/s2b/.targets/dioxus/wasm32-unknown-unknown/release/spike-s2b-dioxus.wasm" \
  "spikes/s2b/dioxus-app/dist" \
  "spikes/s2b/dioxus-app/index.html" \
  "spike-s2b-dioxus"

step browser-leptos node spikes/s2b/tools/measure.mjs spikes/s2b/leptos-app/dist spikes/s2b/logs/browser-leptos.json
step browser-dioxus-web node spikes/s2b/tools/measure.mjs spikes/s2b/dioxus-app/dist spikes/s2b/logs/browser-dioxus-web.json

rm -rf spikes/s2b/shell-dist
mkdir -p spikes/s2b/shell-dist/leptos spikes/s2b/shell-dist/dioxus
cp -a spikes/s2b/leptos-app/dist/. spikes/s2b/shell-dist/leptos/
cp -a spikes/s2b/dioxus-app/dist/. spikes/s2b/shell-dist/dioxus/
cat > spikes/s2b/shell-dist/index.html <<'EOF'
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Meldilorn spike S2b shell</title>
</head>
<body>
  <p id="shell-status">Loading the Leptos page.</p>
  <script>
    location.replace("leptos/index.html?shell=1&load=1");
  </script>
</body>
</html>
EOF

export CARGO_TARGET_DIR="spikes/s2b/.targets/tauri"
step tauri-release cargo build --manifest-path spikes/s2b/Cargo.toml -p spike-s2b-tauri --features shell --release
unset CARGO_TARGET_DIR
stat -c %s spikes/s2b/.targets/tauri/release/spike-s2b-tauri >"$LOG/tauri-release-bytes.txt"

SAMPLES="spikes/s2b/logs/tauri-shell-samples.jsonl"
rm -f "$SAMPLES"

SPIKE_RECORD="$SAMPLES" spikes/s2b/.targets/tauri/release/spike-s2b-tauri >"$LOG/tauri-shell-run.out" 2>&1 &
APP_PID=$!
sleep 3
if [[ -r "/proc/$APP_PID/status" ]]; then
  cat "/proc/$APP_PID/status" >"$LOG/tauri-vmhwm-3s.status"
  echo "vmhwm_after_seconds=3" >>"$LOG/tauri-shell-run.out"
else
  echo "process_missing_at_3s" | tee -a "$OUT"
  exit 1
fi

ready=0
i=0
while [[ "$i" -lt 180 ]]; do
  if [[ -f "$SAMPLES" ]] && grep -q '"load":6' "$SAMPLES"; then
    ready=1
    break
  fi
  i=$((i + 1))
  sleep 1
done
if [[ -r "/proc/$APP_PID/status" ]]; then
  cat "/proc/$APP_PID/status" >"$LOG/tauri-vmhwm-after-samples.status"
fi
kill "$APP_PID" 2>/dev/null || true
wait "$APP_PID" 2>/dev/null || true
APP_PID=""
if [[ "$ready" -ne 1 ]]; then
  echo "EXIT:1 samples_missing" | tee -a "$OUT"
  exit 1
fi
missing=0
while IFS= read -r url; do
  if ! grep -F -q "PAGE_LOAD $url" "$LOG/tauri-shell-run.out"; then
    echo "page_load_missing=$url" | tee -a "$OUT"
    missing=1
  fi
done <<'EOF'
tauri://localhost/leptos/index.html?shell=1&load=1
tauri://localhost/dioxus/index.html?shell=1&load=2
tauri://localhost/leptos/index.html?shell=1&load=3
tauri://localhost/dioxus/index.html?shell=1&load=4
tauri://localhost/leptos/index.html?shell=1&load=5
tauri://localhost/dioxus/index.html?shell=1&load=6
EOF
if [[ "$missing" -ne 0 ]]; then
  echo "EXIT:1 page_load_missing" | tee -a "$OUT"
  exit 1
fi
echo "page_load_proved=A,C,A,C,A,C" | tee -a "$OUT"

set +e
python3 - "$SAMPLES" "$LOG/tauri-shell-summary.txt" >>"$OUT" 2>&1 <<'PY'
import json
import sys
path, out = sys.argv[1], sys.argv[2]
rows = [json.loads(line) for line in open(path) if line.startswith("{")]

def summarize(values):
    if not values:
        raise SystemExit("empty sample list")
    ordered = sorted(values)
    count = len(ordered)
    if count % 2 == 1:
        median = ordered[count // 2]
    else:
        median = (ordered[count // 2 - 1] + ordered[count // 2]) / 2.0
    rank = max(1, min(count, int(__import__("math").ceil(0.9 * count))))
    return {
        "count": count,
        "min": ordered[0],
        "max": ordered[-1],
        "median": median,
        "p90": ordered[rank - 1],
    }

check = summarize([float(i) for i in range(1, 11)])
if check["median"] != 5.5 or check["p90"] != 9.0 or check["min"] != 1.0 or check["max"] != 10.0:
    raise SystemExit("summary self-check failed")

expected = [("leptos", 1), ("dioxus", 2), ("leptos", 3), ("dioxus", 4), ("leptos", 5), ("dioxus", 6)]
if [(row["page"], row["load"]) for row in rows] != expected:
    raise SystemExit("load order is not A,C,A,C,A,C")

pooled = {"leptos": {"pan": [], "diff": []}, "dioxus": {"pan": [], "diff": []}}
lines = [
    "order=A,C,A,C,A,C",
    "warmup=first loop of each load dropped",
    "timed_runs_per_load=10",
    "paint_timed=false",
    "timer=performance.now around the update plus getBoundingClientRect",
]
for row in rows:
    if row["warmup_dropped"] is not True:
        raise SystemExit(f"load {row['load']} did not drop the warmup")
    if row["paint_timed"] is not False:
        raise SystemExit(f"load {row['load']} timed paint")
    if row["order"] != "A,C,A,C,A,C":
        raise SystemExit("order field mismatch")
    if row["graph_circles"] != 500:
        raise SystemExit(f"load {row['load']} graph circles {row['graph_circles']}")
    runs = row["runs"]
    if len(runs) != 10:
        raise SystemExit(f"load {row['load']} run count {len(runs)}")
    for index, run in enumerate(runs, start=1):
        before = run.get("camera_before", "")
        if not isinstance(before, str) or before == "":
            raise SystemExit(f"load {row['load']} run {index} camera before is empty")
        lines.append(f"load={row['load']} run={index} camera_before={before}")
        if run["camera_changed"] is not True:
            raise SystemExit(f"load {row['load']} run {index} camera did not change")
        if run["diff_rows"] != 2000:
            raise SystemExit(f"load {row['load']} run {index} diff rows {run['diff_rows']}")
    pans = [run["pan_ms"] for run in runs]
    diffs = [run["diff_render_ms"] for run in runs]
    pooled[row["page"]]["pan"].extend(pans)
    pooled[row["page"]]["diff"].extend(diffs)
    pan = summarize(pans)
    diff = summarize(diffs)
    lines.append(
        "load={load} page={page} timer_resolution_ms={timer:.3f} pan_median={pan_median:.3f} pan_p90={pan_p90:.3f} diff_median={diff_median:.3f} diff_p90={diff_p90:.3f}".format(
            load=row["load"],
            page=row["page"],
            timer=row["timer_resolution_ms"],
            pan_median=pan["median"],
            pan_p90=pan["p90"],
            diff_median=diff["median"],
            diff_p90=diff["p90"],
        )
    )

for name in ("leptos", "dioxus"):
    pan = summarize(pooled[name]["pan"])
    diff = summarize(pooled[name]["diff"])
    lines.append(f"across_loads page={name}")
    lines.append(
        "pan_one_step_ms count={count} min={min:.3f} median={median:.3f} p90={p90:.3f} max={max:.3f}".format(**pan)
    )
    lines.append(
        "diff_render_prealigned_rows_ms count={count} min={min:.3f} median={median:.3f} p90={p90:.3f} max={max:.3f}".format(**diff)
    )
text = "\n".join(lines) + "\n"
open(out, "w").write(text)
sys.stdout.write(text)
PY
summary_code=$?
set -e
if [[ "$summary_code" -ne 0 ]]; then
  echo "EXIT:$summary_code summary_failed" | tee -a "$OUT"
  exit "$summary_code"
fi
echo "EXIT:0" | tee -a "$OUT"
