#!/bin/bash
# Rebuild the private bridge in a provisioned bundle after editing native/.
set -euo pipefail
crate="$(cd "$(dirname "$0")/.." && pwd)"
work="$crate/.local/cycles"
build="$work/cycles-build"
install="$work/install"
if [[ ! -f "$build/CMakeCache.txt" || ! -f "$install/libn4cycles.dylib" ]]; then
  echo "Run tools/provision.sh before rebuilding the bridge" >&2
  exit 1
fi

cmake --build "$build" --target n4cycles
stage="$(mktemp -d "$work/.bridge.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
DESTDIR="$stage" cmake --install "$build/src/app/n4_bridge"
library="$stage$install/libn4cycles.dylib"
codesign -f -s - "$library"
mv -f "$library" "$install/libn4cycles.dylib"
echo "Rebuilt $install/libn4cycles.dylib"
