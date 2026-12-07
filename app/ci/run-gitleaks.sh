#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Scan the git range base..HEAD with gitleaks 8.30.1.
# Print the tool version before the scan.
# mktemp runs in this shell. The trap is installed in this shell.
# Helpers receive the directory as an argument. The trap removes only that path.
set -euo pipefail

if [[ "$#" -ne 2 ]]; then
  echo "usage: run-gitleaks.sh <repo-root> <base-rev>" >&2
  exit 2
fi

repo="$1"
base="$2"
root="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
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

download_gitleaks() {
  local dest="$1"
  local asset="$2"
  local url="https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/${asset}"
  curl -fsSL -o "${dest}/${asset}" "${url}"
  verify_download "${dest}" "${asset}" "${sums}"
  tar -xzf "${dest}/${asset}" -C "${dest}" gitleaks
}

count_leaks() {
  local report="$1"
  python3 - "${report}" << 'PY'
import json
import pathlib
import sys

path = pathlib.Path(sys.argv[1])
raw = path.read_text() if path.exists() else ""
if raw.strip() == "":
    count = 0
else:
    data = json.loads(raw)
    if not isinstance(data, list):
        print("gitleaks report was not a list", file=sys.stderr)
        sys.exit(1)
    count = len(data)
print(f"gitleaks leak count: {count}")
PY
}

arch="$(uname -m)"
case "${arch}" in
  x86_64) asset="gitleaks_8.30.1_linux_x64.tar.gz" ;;
  aarch64) asset="gitleaks_8.30.1_linux_arm64.tar.gz" ;;
  *)
    echo "unsupported architecture: ${arch}" >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf -- "${work}"' EXIT

download_gitleaks "${work}" "${asset}"
version="$("${work}/gitleaks" version)"
echo "gitleaks version: ${version}"

"${work}/gitleaks" detect \
  --source "${repo}" \
  --log-opts="${base}..HEAD" \
  --redact \
  --report-format json \
  --report-path "${work}/report.json"

count_leaks "${work}/report.json"
