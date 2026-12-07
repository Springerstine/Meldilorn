#!/bin/bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Score the locked question file with the network off.
# Usage: measure.sh MODEL_DIR OUT_DIR
set -euo pipefail
model="${1:?MODEL_DIR}"
out="${2:?OUT_DIR}"
root="/opt/s1b"
mkdir -p "${out}"
net_line="$(python3 - << 'PY'
import socket
import sys
sock = socket.socket()
sock.settimeout(3)
try:
    sock.connect(("1.1.1.1", 443))
except OSError as err:
    print("network_check=closed %s: %s" % (type(err).__name__, err))
else:
    print("network_check=open")
    sys.exit(3)
PY
)"
printf '%s\n' "${net_line}"
qhash="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["weight_sha256"])' "${root}/questions.json")"
rhash="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["revision"])' "${root}/questions.json")"
phash="$(awk '$2=="model.safetensors" { print $1 }' "${root}/pins/checkpoint.sha256")"
prev="$(awk 'NF { print $1 }' "${model}/revision.txt")"
if [ "${qhash}" != "${phash}" ]; then
  echo "question file weight hash does not match the pin" >&2
  exit 1
fi
if [ "${prev}" != "${rhash}" ]; then
  echo "revision.txt does not match the question file" >&2
  exit 1
fi
sum_log="$(mktemp)"
trap 'rm -rf "${work:-}" "${sum_log}"' EXIT INT TERM
(
  cd "${model}"
  sha256sum -c "${root}/pins/checkpoint.sha256"
) | tee "${sum_log}"
work="$(mktemp -d)"
cp -r "${model}/." "${work}/"
spike-s1-laya --model-dir "${work}" --questions "${root}/questions.json" > "${out}/rust.json"
python3 "${root}/reference.py" "${work}" "${root}/questions.json" "${out}/python.json"
set +e
python3 "${root}/compare.py" "${out}/rust.json" "${out}/python.json" "${root}/tolerance.json" "${root}/s1-recorded.json" > "${out}/parity.json"
code="$?"
set -e
if [ "${code}" -gt 1 ]; then
  exit "${code}"
fi
echo "compare_exit=${code}"
if [ -f "${out}/stamp.txt" ]; then
  printf '%s\n' "${net_line}" >> "${out}/stamp.txt"
  printf 'compare_exit=%s\n' "${code}" >> "${out}/stamp.txt"
fi
if [ -f "${out}/stamp.txt" ]; then
  python3 - "${out}" << 'PY'
import json
import sys
from pathlib import Path
out = Path(sys.argv[1])
stamp = {}
for line in (out / "stamp.txt").read_text(encoding="utf-8").splitlines():
    if "=" not in line:
        continue
    key, value = line.split("=", 1)
    stamp[key] = value
stamp["container_python"] = sys.version.split()[0]
for name in ("rust.json", "python.json", "parity.json"):
    path = out / name
    if not path.is_file():
        continue
    body = json.loads(path.read_text(encoding="utf-8"))
    stamped = {"stamp": stamp}
    for key, value in body.items():
        if key != "stamp":
            stamped[key] = value
    path.write_text(json.dumps(stamped, indent=2) + "\n", encoding="utf-8")
text = (out / "stamp.txt").read_text(encoding="utf-8")
if not text.endswith("\n"):
    text += "\n"
(out / "run.txt").write_text(text, encoding="utf-8")
PY
  if [ -s "${sum_log}" ]; then
    printf '\n' >> "${out}/run.txt"
    cat "${sum_log}" >> "${out}/run.txt"
  fi
fi
exit 0
