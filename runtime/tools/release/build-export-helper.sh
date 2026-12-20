#!/usr/bin/env bash
# Build the standalone GPL MP4 encoder from the matching source archives.
# Unpack both archives into SOURCES, then run this recipe with four paths/values:
# bash build-export-helper.sh SOURCES BUILD PREFIX JOBS
set -euo pipefail

sources=$1
build=$2
prefix=$3
jobs=$4
recipe_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# The npm package places both pins beside this recipe. The repository keeps
# the FFmpeg pin one level up for use by its other builds.
ffmpeg_pin="$recipe_dir/ffmpeg.json"
if [[ ! -f "$ffmpeg_pin" ]]; then
  ffmpeg_pin="$recipe_dir/../ffmpeg.json"
fi
ffmpeg_pin="${5:-$ffmpeg_pin}"
x264_pin="$recipe_dir/x264.json"
host="$(uname -s)-$(uname -m)"
python=python3
make_command=make
ffmpeg_exe=ffmpeg
ffmpeg_configure=()
x264_env=(env)
x264_configure=(--enable-static --disable-cli --disable-opencl
  --disable-swscale --disable-lavf --disable-ffms --disable-gpac --disable-lsmash)

unset PKG_CONFIG_PATH PKG_CONFIG_LIBDIR PKG_CONFIG_SYSROOT_DIR
unset DYLD_LIBRARY_PATH LD_LIBRARY_PATH LIBRARY_PATH CPATH CFLAGS CXXFLAGS CPPFLAGS LDFLAGS

case "$host" in
  Darwin-arm64)
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
    export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
    export CC=/usr/bin/clang
    ffmpeg_configure+=(--arch=aarch64 --target-os=darwin --cc="$CC"
      "--extra-cflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
      "--extra-ldflags=-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET")
    ;;
  Linux-x86_64)
    export CC="${CC:-clang}"
    ffmpeg_configure+=(--arch=x86_64 --target-os=linux --cc="$CC")
    ;;
  MSYS_NT-*-x86_64|MINGW64_NT-*-x86_64)
    python=python
    export PATH="$(cygpath -u "$NOTHING_MSVC_BIN"):$PATH"
    [[ -x /usr/bin/make.exe ]] || pacman -S --needed --noconfirm make
    [[ -x /usr/bin/pkg-config.exe ]] || pacman -S --needed --noconfirm pkgconf
    nasm="$(command -v nasm || true)"
    if [[ -z "$nasm" ]]; then
      pacman -S --needed --noconfirm mingw-w64-ucrt-x86_64-nasm
      nasm=/ucrt64/bin/nasm.exe
    fi
    make_command=/usr/bin/make
    sources="$(cygpath -u "$sources")"
    build="$(cygpath -u "$build")"
    prefix="$(cygpath -u "$prefix")"
    ffmpeg_pin="$(cygpath -u "$ffmpeg_pin")"
    x264_env+=(CC=cl.exe "AS=$nasm" CFLAGS=-MT)
    x264_configure+=(--host=x86_64-w64-mingw32)
    ffmpeg_configure+=(--toolchain=msvc --target-os=win64 --arch=x86_64
      "--x86asmexe=$nasm" --pkg-config=/usr/bin/pkg-config --extra-cflags=-MT)
    ffmpeg_exe=ffmpeg.exe
    ;;
  *)
    echo "Unsupported build host: $host" >&2
    exit 1
    ;;
esac

read_pin() {
  "$python" - "$1" "$2" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as pin:
    print(json.load(pin)[sys.argv[2]])
PY
}

ffmpeg_source="$sources/ffmpeg-$(read_pin "$ffmpeg_pin" version)"
x264_source="$sources/x264-$(read_pin "$x264_pin" snapshot)"
x264_prefix="$build/x264"
mkdir -p "$build" "$prefix/bin"
(
  cd "$x264_source"
  "${x264_env[@]}" ./configure --prefix="$x264_prefix" \
    "${x264_configure[@]}"
  "$make_command" -j"$jobs" install-lib-static
)

# FFmpeg's MSVC build uses relative paths from its source directory. The
# package extracts a second pristine tree for this build on that platform.
ffmpeg_build="$build/ffmpeg"
configure="$ffmpeg_source/configure"
if [[ "$ffmpeg_exe" == ffmpeg.exe ]]; then
  ffmpeg_build="$ffmpeg_source"
  configure=./configure
fi
mkdir -p "$ffmpeg_build"
(
  cd "$ffmpeg_build"
  export PKG_CONFIG_LIBDIR="$x264_prefix/lib/pkgconfig"
  "$configure" --enable-static --disable-shared \
    --disable-autodetect --disable-network --disable-doc --disable-debug \
    --disable-avdevice --disable-ffplay --disable-ffprobe --disable-iconv \
    --enable-gpl --disable-nonfree --enable-libx264 \
    --disable-everything --enable-protocol=file,pipe \
    --enable-demuxer=rawvideo,pcm_f32le --enable-decoder=rawvideo,pcm_f32le \
    --enable-encoder=libx264,aac --enable-muxer=mp4,hash \
    --enable-filter=scale,format,colorspace,aresample \
    "${ffmpeg_configure[@]}"
  "$make_command" -j"$jobs" "$ffmpeg_exe"
  install -m 755 "$ffmpeg_exe" "$prefix/bin/ffmpeg-nothing-export${ffmpeg_exe#ffmpeg}"
)
