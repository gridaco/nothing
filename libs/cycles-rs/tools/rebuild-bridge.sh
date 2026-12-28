#!/bin/bash
# Rebuild the private bridge in a provisioned bundle after editing native/.
set -euo pipefail
# An SDK directory on the host's link path can give the standalone bridge
# an unresolvable dependency on a private copy of libc++.
unset LIBRARY_PATH
crate="$(cd "$(dirname "$0")/.." && pwd)"
work="$crate/.local/cycles"
build="$work/cycles-build"
install="$work/install"
if [[ ! -f "$build/CMakeCache.txt" || ! -f "$install/libcycles_rs.dylib" ]]; then
  echo "Run tools/provision.sh before rebuilding the bridge" >&2
  exit 1
fi

cmake --build "$build" --target cycles_rs
stage="$(mktemp -d "$work/.bridge.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
DESTDIR="$stage" cmake --install "$build/src/app/cycles_rs_bridge"
library="$stage$install/libcycles_rs.dylib"
codesign -f -s - "$library"
mv -f "$library" "$install/libcycles_rs.dylib"
echo "Rebuilt $install/libcycles_rs.dylib"
