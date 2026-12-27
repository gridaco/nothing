#!/usr/bin/env bash
# Build the pinned FFmpeg used by the Windows media smoke test in MSYS2.
set -euo pipefail

tools=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
build=$(cygpath -u "$NOTHING_FFMPEG_BUILD")
export PATH="$(cygpath -u "$NOTHING_MSVC_BIN"):$PATH"
command -v make >/dev/null || pacman -S --needed --noconfirm make

version=$(node -p 'require(process.argv[1]).version' "$(cygpath -m "$tools/ffmpeg.json")")
checksum=$(node -p 'require(process.argv[1]).sha256' "$(cygpath -m "$tools/ffmpeg.json")")
name="ffmpeg-$version"
mkdir -p "$build"
cd "$build"
curl --fail --location --silent --show-error --retry 3 \
  --proto '=https' --proto-redir '=https' -o "$name.tar.xz" "https://ffmpeg.org/releases/$name.tar.xz"
printf '%s  %s\n' "$checksum" "$name.tar.xz" | sha256sum -c -
tar -xf "$name.tar.xz"
cd "$name"

./configure --toolchain=msvc --arch=x86_64 --target-os=win64 --prefix="$build/install" \
  --enable-shared --disable-static --disable-autodetect --disable-everything \
  --disable-network --disable-doc --disable-debug --disable-ffplay --disable-x86asm \
  --enable-protocol=file,pipe --enable-demuxer=mov,wav --enable-decoder=h264,pcm_s16le \
  --enable-parser=h264 --enable-encoder=pcm_s16le,pcm_f32le,rawvideo --enable-muxer=wav,pcm_f32le,rawvideo \
  --enable-indev=lavfi --enable-filter=aformat,anull,aresample,colorspace,crop,format,null,pad,scale,sine,trim
make -j"${NUMBER_OF_PROCESSORS:-4}" > "$build/make.log" 2>&1 || { tail -100 "$build/make.log"; exit 1; }
# Let FFmpeg install the binaries under their versioned DLL names. Copy the
# headers separately to avoid quoting issues in its MSYS2 header install rule.
make install-progs install-libs > "$build/install.log" 2>&1 || { tail -100 "$build/install.log"; exit 1; }
prefix="$build/install"
cp "$prefix/bin/"*.lib "$prefix/lib/"
for library in libavcodec libavfilter libavformat libavutil; do
  mkdir -p "$prefix/include/$library"
  cp "$library/"*.h "$prefix/include/$library/"
done
