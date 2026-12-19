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
FLAVOR=${1:-cpu}
case "$FLAVOR" in
  cpu) WHEEL=onnxruntime ;;
  gpu) WHEEL=onnxruntime-gpu ;;
  *) echo "usage: $0 [cpu|gpu]" >&2; exit 2 ;;
esac

DEST="${XDG_CACHE_HOME:-$HOME/.cache}/mtg-bot/onnxruntime-$FLAVOR-$VERSION"
LIB="$DEST/onnxruntime/capi/libonnxruntime.so.$VERSION"
if [[ ! -f "$LIB" ]]; then
  uv pip install --quiet --no-deps --python-platform "$(uname -m)-manylinux_2_28" \
    --python-version 3.12 --target "$DEST" "$WHEEL==$VERSION"
fi
echo "$LIB"
