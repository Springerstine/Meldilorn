#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Build the Leptos page to wasm.
# mktemp runs in this shell. The trap is installed in this shell.
# Helpers receive the directory as an argument. The trap removes only that path.
set -euo pipefail

root="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
ui="${root}/meldi-ui"
dist="${root}/dist"
sums="${root}/ci/checksums.sha256"

verify_download() {
  local dest="$1"
  local name="$2"
  local sums_file="$3"
  grep -F "  ${name}" "${sums_file}" > "${dest}/one.txt"
  if [[ ! -s "${dest}/one.txt" ]]; then
    echo "no stored checksum for ${name}" >&2
    exit 1
  fi
  (
    cd "${dest}"
    sha256sum -c --quiet one.txt
  )
  echo "checksum ok: ${name}" >&2
}

download_bindgen() {
  local dest="$1"
  local triple="$2"
  local name="wasm-bindgen-0.2.130-${triple}.tar.gz"
  local url="https://github.com/rustwasm/wasm-bindgen/releases/download/0.2.130/${name}"
  curl -fsSL -o "${dest}/${name}" "${url}"
  verify_download "${dest}" "${name}" "${sums}"
  tar -xzf "${dest}/${name}" -C "${dest}"
  echo "${dest}/wasm-bindgen-0.2.130-${triple}/wasm-bindgen"
}

work="$(mktemp -d)"
trap 'rm -rf -- "${work}"' EXIT

arch="$(uname -m)"
case "${arch}" in
  x86_64) triple="x86_64-unknown-linux-musl" ;;
  aarch64) triple="aarch64-unknown-linux-musl" ;;
  *)
    echo "unsupported architecture: ${arch}" >&2
    exit 1
    ;;
esac

bind="$(download_bindgen "${work}" "${triple}")"
"${bind}" --version

cd "${root}"
cargo build --locked -p meldi-ui --target wasm32-unknown-unknown --release
mkdir -p "${dist}"
wasm_file="${root}/target/wasm32-unknown-unknown/release/meldi-ui.wasm"
"${bind}" --target no-modules --out-name meldi-ui --out-dir "${dist}" "${wasm_file}"
# WebKit does not fetch wasm from the tauri: scheme. Embed the bytes in the glue.
wasm_b64="$(base64 -w 0 "${dist}/meldi-ui_bg.wasm")"
cat >> "${dist}/meldi-ui.js" << EOF
wasm_bindgen(Uint8Array.from(atob("${wasm_b64}"), (c) => c.charCodeAt(0))).catch((error) => {
  document.documentElement.dataset.bootError = String(error);
});
EOF
cp "${ui}/index.html" "${dist}/index.html"
cp "${ui}/boot.js" "${dist}/boot.js"

python3 - "${dist}" "${dist}/index.html" << 'PY'
import pathlib
import re
import sys

dist = pathlib.Path(sys.argv[1])
html = pathlib.Path(sys.argv[2]).read_text()
names = re.findall(r'src="\./([^"]+)"', html)
if "meldi-ui.js" not in names:
    raise SystemExit("index.html does not load ./meldi-ui.js")
for name in names:
    path = dist / name
    if not path.is_file():
        raise SystemExit(f"index.html loads {name}, and that file is not in {dist}")
PY
if [[ ! -f "${dist}/meldi-ui_bg.wasm" ]]; then
  echo "meldi-ui_bg.wasm is missing from ${dist}" >&2
  exit 1
fi
echo "frontend wasm build: exit 0"
