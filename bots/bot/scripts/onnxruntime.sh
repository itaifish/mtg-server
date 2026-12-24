#!/usr/bin/env bash
# Installs the ONNX Runtime shared library that `mtg-bot infer` and its tests
# load, and prints its path. The CPU build comes from the `onnxruntime` wheel
# and the CUDA build from `onnxruntime-gpu`:
#
#   bots/bot/scripts/onnxruntime.sh          # CPU, for tests and the toy gate
#   bots/bot/scripts/onnxruntime.sh gpu      # CUDA 12, for the L4 host
#
# The tests look in the CPU location below when ORT_DYLIB_PATH is unset.
set -euo pipefail

VERSION=1.32.0
# The SHA-256 of libonnxruntime.so.$VERSION in each wheel, by flavor and
# machine. The Dockerfile pins the same release by the SHA-256 of its archive
# on GitHub, whose library is another build.
declare -A LIB_SHA256=(
  [cpu-x86_64]=6c1585d1bbf45b0712ea4a21b705c5fcb4ba04ff2e30f1fbf81a49faf658638f
  [cpu-aarch64]=49852228a93995158b2a813d4df487d47a1b76b0eaa894507ef49e91b6d7954a
  [gpu-x86_64]=61fa9201253ff6365ffc7a32e3f2a7ff1b26eefa39c57f0896b39c41b87f9b10
)
FLAVOR=${1:-cpu}
case "$FLAVOR" in
  cpu) WHEEL=onnxruntime ;;
  gpu) WHEEL=onnxruntime-gpu ;;
  *) echo "usage: $0 [cpu|gpu]" >&2; exit 2 ;;
esac

MACHINE=$(uname -m)
PINNED=${LIB_SHA256[$FLAVOR-$MACHINE]:-}
if [[ -z "$PINNED" ]]; then
  echo "no SHA-256 is pinned for the $FLAVOR library on $MACHINE" >&2
  exit 1
fi

DEST="${XDG_CACHE_HOME:-$HOME/.cache}/mtg-bot/onnxruntime-$FLAVOR-$VERSION"
LIB="$DEST/onnxruntime/capi/libonnxruntime.so.$VERSION"
if [[ ! -f "$LIB" ]]; then
  uv pip install --quiet --no-deps --python-platform "$MACHINE-manylinux_2_28" \
    --python-version 3.12 --target "$DEST" "$WHEEL==$VERSION"
fi
if ! echo "$PINNED  $LIB" | sha256sum --check --status -; then
  echo "$LIB does not have the pinned SHA-256 $PINNED" >&2
  exit 1
fi
echo "$LIB"
