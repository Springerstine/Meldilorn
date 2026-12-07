# SPDX-License-Identifier: Apache-2.0 OR MIT
# Fetch the pinned Laya revision into a local directory.
# The spike binary does not call this script. Run it yourself before a measured run.
# Usage: ./fetch-weights.sh [dest-dir]
set -eu
dest="${1:-model}"
rev="ad9acb9735027bc4eabc1dfb2a15d58bfec0c772"
base="https://huggingface.co/convaiinnovations/laya/resolve/${rev}"
mkdir -p "${dest}/encoder" "${dest}/tokenizer"
curl -fsSL "${base}/encoder/config.json" -o "${dest}/encoder/config.json"
curl -fsSL "${base}/rl_agent_config.json" -o "${dest}/rl_agent_config.json"
curl -fsSL "${base}/tokenizer/tokenizer.json" -o "${dest}/tokenizer/tokenizer.json"
curl -fsSL "${base}/tokenizer/tokenizer_config.json" -o "${dest}/tokenizer/tokenizer_config.json"
curl -fL --retry 3 "${base}/model.safetensors" -o "${dest}/model.safetensors"
expected="891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c"
got="$(sha256sum "${dest}/model.safetensors" | awk 'NR==1 { print $1 }')"
if [ "${got}" != "${expected}" ]; then
  echo "weight sha256 mismatch: got ${got}" >&2
  rm -f "${dest}/model.safetensors"
  exit 1
fi
printf '%s\n' "${rev}" > "${dest}/revision.txt"
echo "Wrote ${dest} for revision ${rev}"
echo "weight sha256 ok"
