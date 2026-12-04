#!/usr/bin/env bash
# Build the pinned shared media libraries and executables for the npm runtime.
set -euo pipefail

sources=$1
build=$2
prefix=$3
jobs=$4
# The published build recipe ships with a copy of the source pin beside it.
ffmpeg_config="${5:-$(dirname "${BASH_SOURCE[0]}")/ffmpeg.json}"
ffmpeg_version="$(python3 - "$ffmpeg_config" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as config:
    print(json.load(config)["version"])
PY
)"
sdk="$(xcrun --sdk macosx --show-sdk-path)"
ffmpeg_source="$sources/ffmpeg-$ffmpeg_version"
ffmpeg_build="$build/ffmpeg"

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}" SDKROOT="$sdk"
export CC=/usr/bin/clang CXX=/usr/bin/clang++
unset PKG_CONFIG_PATH PKG_CONFIG_LIBDIR DYLD_LIBRARY_PATH LIBRARY_PATH CPATH CFLAGS CXXFLAGS CPPFLAGS LDFLAGS
cmake_args=(
  -G Ninja "-DCMAKE_OSX_SYSROOT=$sdk"
  "-DCMAKE_OSX_DEPLOYMENT_TARGET=$MACOSX_DEPLOYMENT_TARGET"
  -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_BUILD_TYPE=Release
)

mkdir -p "$ffmpeg_build"
(
  cd "$ffmpeg_build"
  "$ffmpeg_source/configure" \
    "--prefix=$prefix/ffmpeg" \
    --arch=aarch64 --target-os=darwin --cc=/usr/bin/clang \
    --enable-shared --disable-static \
    --disable-autodetect --disable-network --disable-doc --disable-debug \
    --disable-ffplay --disable-gpl --disable-nonfree \
    "--extra-cflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET" \
    "--extra-ldflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
  make -j"$jobs"
  make install
)

cmake "${cmake_args[@]}" -S "$sources/SDL2-2.32.10" -B "$build/sdl2" \
  "-DCMAKE_INSTALL_PREFIX=$prefix/sdl2" \
  -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TEST=OFF -DSDL_TESTS=OFF \
  -DSDL_HIDAPI=OFF -DSDL_VIDEO=OFF
cmake --build "$build/sdl2" --parallel "$jobs"
cmake --install "$build/sdl2"

cmake "${cmake_args[@]}" -S "$sources/libwebp-1.6.0" -B "$build/webp" \
  "-DCMAKE_INSTALL_PREFIX=$prefix/webp" \
  -DBUILD_SHARED_LIBS=ON \
  -DWEBP_BUILD_ANIM_UTILS=OFF -DWEBP_BUILD_CWEBP=OFF \
  -DWEBP_BUILD_DWEBP=OFF -DWEBP_BUILD_GIF2WEBP=OFF \
  -DWEBP_BUILD_IMG2WEBP=OFF -DWEBP_BUILD_VWEBP=OFF \
  -DWEBP_BUILD_WEBPINFO=OFF -DWEBP_BUILD_LIBWEBPMUX=OFF \
  -DWEBP_BUILD_WEBPMUX=OFF -DWEBP_BUILD_EXTRAS=OFF
cmake --build "$build/webp" --parallel "$jobs"
cmake --install "$build/webp"
