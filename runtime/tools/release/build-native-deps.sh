#!/usr/bin/env bash
# Build the pinned shared media libraries and executables for the npm runtime.
set -euo pipefail

sources=$1
build=$2
prefix=$3
jobs=$4
# The published build recipe ships with a copy of the source pin beside it.
ffmpeg_config="${5:-$(dirname "${BASH_SOURCE[0]}")/ffmpeg.json}"
host="$(uname -s)-$(uname -m)"
windows=false
python=python3
case "$host" in
  MSYS_NT-*-x86_64|MINGW64_NT-*-x86_64)
    windows=true
    python=python
    sources="$(cygpath -u "$sources")"
    build="$(cygpath -u "$build")"
    prefix="$(cygpath -u "$prefix")"
    ffmpeg_config="$(cygpath -u "$ffmpeg_config")"
    ;;
esac
ffmpeg_version="$($python - "$ffmpeg_config" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as config:
    print(json.load(config)["version"])
PY
)"
ffmpeg_source="$sources/ffmpeg-$ffmpeg_version"
ffmpeg_build="$build/ffmpeg"
configure="$ffmpeg_source/configure"
make_command=make

unset PKG_CONFIG_PATH PKG_CONFIG_LIBDIR DYLD_LIBRARY_PATH LD_LIBRARY_PATH LIBRARY_PATH
unset CPATH CFLAGS CXXFLAGS CPPFLAGS LDFLAGS
cmake_args=(-G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_LIBDIR=lib)
ffmpeg_args=()
sdl_args=(-DSDL_HIDAPI=OFF -DSDL_VIDEO=OFF)

case "$host" in
  Darwin-arm64)
    sdk="$(xcrun --sdk macosx --show-sdk-path)"
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}" SDKROOT="$sdk"
    export CC=/usr/bin/clang CXX=/usr/bin/clang++
    cmake_args+=(
      "-DCMAKE_OSX_SYSROOT=$sdk"
      "-DCMAKE_OSX_DEPLOYMENT_TARGET=$MACOSX_DEPLOYMENT_TARGET"
      -DCMAKE_OSX_ARCHITECTURES=arm64
    )
    ffmpeg_args+=(
      --arch=aarch64 --target-os=darwin --cc="$CC"
      "--extra-cflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
      "--extra-ldflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
    )
    ;;
  Linux-x86_64)
    export CC="${CC:-clang}" CXX="${CXX:-clang++}"
    ffmpeg_args+=(--arch=x86_64 --target-os=linux --cc="$CC")
    # Load the distribution's ALSA and PulseAudio backends at runtime.
    sdl_args+=(
      -DSDL_ALSA=ON -DSDL_ALSA_SHARED=ON
      -DSDL_PULSEAUDIO=ON -DSDL_PULSEAUDIO_SHARED=ON
      -DSDL_PIPEWIRE=OFF -DSDL_JACK=OFF -DSDL_SNDIO=OFF -DSDL_LIBSAMPLERATE=OFF
    )
    ;;
  MSYS_NT-*-x86_64|MINGW64_NT-*-x86_64)
    # MSYS ships a different link.exe. Only the MSVC linker can produce the
    # import libraries for this target.
    export PATH="$(cygpath -u "$NOTHING_MSVC_BIN"):$PATH"
    [[ -x /usr/bin/make.exe ]] || pacman -S --needed --noconfirm make
    make_command=/usr/bin/make
    # Match the native MSYS2 build path used by the Windows playback check.
    ffmpeg_build="$ffmpeg_source"
    configure=./configure
    nasm="$(command -v nasm || true)"
    if [[ -z "$nasm" ]]; then
      pacman -S --needed --noconfirm mingw-w64-ucrt-x86_64-nasm
      nasm=/ucrt64/bin/nasm.exe
    fi
    ffmpeg_args+=(--toolchain=msvc --target-os=win64 --arch=x86_64 "--x86asmexe=$nasm")
    cmake_args+=(-DCMAKE_C_COMPILER=cl.exe -DCMAKE_CXX_COMPILER=cl.exe)
    ;;
  *)
    echo "Unsupported build host: $host" >&2
    exit 1
    ;;
esac

mkdir -p "$ffmpeg_build"
(
  cd "$ffmpeg_build"
  "$configure" \
    "--prefix=$prefix/ffmpeg" \
    --enable-shared --disable-static \
    --disable-autodetect --disable-network --disable-doc --disable-debug \
    --disable-ffplay --disable-gpl --disable-nonfree \
    "${ffmpeg_args[@]}"
  "$make_command" -j"$jobs"
  if $windows; then
    # FFmpeg's Windows header install rule can exceed the MSYS shell's command
    # length. Install the versioned DLLs and copy the C adapter inputs separately.
    "$make_command" install-progs install-libs
    cp "$prefix/ffmpeg/bin/"*.lib "$prefix/ffmpeg/lib/"
    for library in libavcodec libavfilter libavformat libavutil; do
      mkdir -p "$prefix/ffmpeg/include/$library"
      cp "$ffmpeg_source/$library/"*.h "$prefix/ffmpeg/include/$library/"
    done
  else
    "$make_command" install
  fi
)

cmake "${cmake_args[@]}" -S "$sources/SDL2-2.32.10" -B "$build/sdl2" \
  "-DCMAKE_INSTALL_PREFIX=$prefix/sdl2" \
  -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TEST=OFF -DSDL_TESTS=OFF \
  "${sdl_args[@]}"
cmake --build "$build/sdl2" --parallel "$jobs"
cmake --install "$build/sdl2"
if [[ "$host" == Linux-x86_64 ]]; then
  config="$prefix/sdl2/include/SDL2/SDL_config.h"
  for driver in ALSA PULSEAUDIO; do
    if ! grep -q "^#define SDL_AUDIO_DRIVER_${driver}_DYNAMIC " "$config"; then
      echo "SDL did not build the dynamically loaded $driver audio backend" >&2
      exit 1
    fi
  done
fi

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
