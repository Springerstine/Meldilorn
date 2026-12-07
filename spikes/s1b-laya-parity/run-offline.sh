#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Build the measurement image from pinned wheels and run it with the network off.
# Usage: ./run-offline.sh MODEL_DIR OUT_DIR WHEEL_DIR
# This script calls sudo podman. It does not try a second store.
# Rootless podman load drops the registry manifest digest.
# The pin in pins/base-image.txt stays in the root store from the original pull.
set -euo pipefail
model="${1:?MODEL_DIR}"
out="${2:?OUT_DIR}"
wheels="${3:?WHEEL_DIR}"
here="$(CDPATH= cd -- "$(dirname "$0")" && pwd)"
image="$(tr -d '[:space:]' < "${here}/pins/base-image.txt")"
req="${here}/pins/requirements.txt"
python3 - "${req}" "${wheels}" << 'PY'
import hashlib
import sys
from pathlib import Path
req = Path(sys.argv[1]).read_text(encoding="utf-8")
wheel_dir = Path(sys.argv[2])
wanted = {}
name = None
for raw in req.splitlines():
    line = raw.strip()
    if not line or line.startswith("#"):
        continue
    if line.endswith("\\"):
        line = line[:-1].strip()
    if line.startswith("--hash=sha256:"):
        wanted[name] = line.split(":", 1)[1]
        continue
    if "==" in line:
        name = line.split("==", 1)[0].strip()
found = {}
for path in wheel_dir.iterdir():
    if path.suffix != ".whl":
        continue
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    found[digest] = path.name
missing = [name for name, digest in wanted.items() if digest not in found]
if missing:
    sys.stderr.write("wheel hash mismatch or missing file: %s\n" % ", ".join(missing))
    sys.exit(1)
print("wheel hashes ok: %d" % len(wanted))
PY
ctx="$(mktemp -d)"
trap 'rm -rf "${ctx}"' EXIT
mkdir -p "${ctx}/wheels" "${ctx}/s1b/pins"
cp -a "${wheels}/." "${ctx}/wheels/"
cp "${here}/questions.json" "${here}/tolerance.json" "${here}/s1-recorded.json" "${ctx}/s1b/"
cp "${here}/compare.py" "${here}/reference.py" "${here}/measure.sh" "${ctx}/s1b/"
cp "${here}/pins/requirements.txt" "${here}/pins/checkpoint.sha256" "${ctx}/s1b/pins/"
cp "${here}/Dockerfile" "${ctx}/Dockerfile"
bin="${here}/../../target/release/spike-s1-laya"
if [ ! -x "${bin}" ]; then
  echo "missing release binary ${bin}" >&2
  exit 1
fi
cp "${bin}" "${ctx}/spike-s1-laya"
chmod 755 "${ctx}/spike-s1-laya" "${ctx}/s1b/measure.sh"
if ! sudo podman image exists "${image}" >/dev/null 2>&1; then
  echo "pinned base image is not in the root podman store: ${image}" >&2
  exit 1
fi
repo_root="$(CDPATH= cd -- "${here}/../.." && pwd)"
if [ -n "$(git -C "${repo_root}" status --porcelain)" ]; then
  echo "work tree is dirty. Commit the code before the measurement." >&2
  exit 1
fi
sudo podman build --network none -t s1b-parity:local -f "${ctx}/Dockerfile" "${ctx}"
image_id="$(sudo podman image inspect s1b-parity:local --format '{{.Id}}')"
binary_sha="$(sha256sum "${bin}" | awk 'NR==1 { print $1 }')"
started="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
mkdir -p "${out}"
{
  printf 'git_sha=%s\n' "$(git -C "${repo_root}" rev-parse HEAD)"
  printf 'binary_path=%s\n' "${bin}"
  printf 'binary_sha256=%s\n' "${binary_sha}"
  printf 'image_name=%s\n' "localhost/s1b-parity:local"
  printf 'image_id=%s\n' "${image_id}"
  printf 'base_image=%s\n' "${image}"
  printf 'started_utc=%s\n' "${started}"
  printf 'rustc=%s\n' "$(rustc --version)"
  printf 'cargo=%s\n' "$(cargo --version)"
  printf 'podman=%s\n' "$(sudo podman --version)"
} > "${out}/stamp.txt"
sudo podman run --rm --network none \
  -v "${model}:/model:ro" \
  -v "${out}:/out" \
  s1b-parity:local /model /out
echo "wrote ${out}"
