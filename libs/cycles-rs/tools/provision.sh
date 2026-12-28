#!/bin/bash
# Build the pinned Cycles bundle for cycles-rs on Apple Silicon macOS.
# Needs Xcode, Git, Git LFS, Ninja, CMake, and Python 3. Downloads about 2.6 GB.
set -euo pipefail
# An SDK directory on the host's link path can give the standalone bridge
# an unresolvable dependency on a private copy of libc++.
unset LIBRARY_PATH
if [[ "$(uname -s)-$(uname -m)" != Darwin-arm64 ]]; then
  echo "Cycles provisioning requires macOS arm64" >&2
  exit 1
fi
crate="$(cd "$(dirname "$0")/.." && pwd)"
work="$crate/.local/cycles"
install="$work/install"
mkdir -p "$work"
cd "$work"
if [[ -L "$install" || ( -e "$install" && ! -d "$install" ) ]]; then
  echo "Expected a bundle directory at $install" >&2
  exit 1
fi

# Fetch a release tag and insist on the commit it named when this was written.
fetch() { # directory, repository, tag, commit
  [ -d "$1" ] || git clone --depth 1 --branch "$3" "$2" "$1"
  local found
  found="$(git -C "$1" rev-parse HEAD)"
  if [ "$found" != "$4" ]; then
    echo "$1 is at $found; $3 was $4 when this bundle was qualified" >&2
    exit 1
  fi
}

# Reuse the source and build trees on subsequent invocations.
fetch cycles https://projects.blender.org/blender/cycles.git v5.3.0 b3f6262640f1a2f2d10b55b6ffccbf310ce0f981
if [ ! -f cycles/.cycles-rs-libraries ]; then
  (cd cycles && python3 src/cmake/make_update.py)
  touch cycles/.cycles-rs-libraries
fi
for patch in "$crate"/patches/*.patch; do
  git -C cycles apply --reverse --check "$patch" 2>/dev/null || git -C cycles apply "$patch"
done
cmake -S cycles -B cycles-build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$install" -DCYCLES_RS_BRIDGE_DIR="$crate/native" \
  -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0 \
  -DWITH_CYCLES_USD=OFF -DWITH_CYCLES_HYDRA_RENDER_DELEGATE=OFF -DWITH_CYCLES_ALEMBIC=OFF \
  -DWITH_CYCLES_OSL=OFF -DWITH_CYCLES_OPENVDB=OFF -DWITH_CYCLES_NANOVDB=OFF -DWITH_CYCLES_OPENSUBDIV=OFF
cmake --build cycles-build

# Stage the install so CMake can rewrite Mach-O load commands on fresh copies.
# Keep the previous bundle in place until the new build and dependencies are ready.
stage="$(mktemp -d "$work/.install.XXXXXX")"
cleanup() {
  if [ -d "$stage/previous" ] && [ ! -e "$install" ]; then
    mv "$stage/previous" "$install" || return
  fi
  rm -rf "$stage"
}
trap cleanup EXIT
DESTDIR="$stage" cmake --install cycles-build
bundle="$stage$install"

# Cycles' precompiled OpenImageIO statically includes libheif (LGPL-3). Replace it with a build
# that has no HEIF support and depends only on libraries Cycles already ships.
libraries="$work/cycles/lib/macos_arm64"
fetch oiio https://github.com/AcademySoftwareFoundation/OpenImageIO.git v3.1.16.0 f3f12ab761fbccaa644937780e7246674033c407
fetch tiff https://gitlab.com/libtiff/libtiff.git v4.7.1 5fe20d0e9aba49a6a350ed533459d1505203838f
cmake -S tiff -B tiff-build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$work/tiff-install" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0 -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DCMAKE_INSTALL_LIBDIR=lib \
  -DCMAKE_FIND_FRAMEWORK=NEVER -DCMAKE_IGNORE_PREFIX_PATH="/opt/homebrew;/usr/local" \
  -Dtiff-tools=OFF -Dtiff-contrib=OFF -Dtiff-tests=OFF -Dtiff-docs=OFF -Dwebp=OFF -Dzstd=OFF -Dlzma=OFF -Djbig=OFF \
  -Dlerc=OFF -Dlibdeflate=OFF -Djpeg=OFF -Dold-jpeg=OFF -Djpeg12=OFF -Dzlib=ON -Dcxx=OFF
cmake --build tiff-build --target install
# A CMake prefix shared with OpenUSD can offer a dynamic JPEG target. Use
# the bundle's static archive even when that package is discoverable.
cmake -S oiio -B oiio-build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$work/oiio-install" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0 -DCMAKE_CXX_STANDARD=20 -DCMAKE_FIND_FRAMEWORK=NEVER \
  -DCMAKE_IGNORE_PREFIX_PATH="/opt/homebrew;/usr/local" \
  -DCMAKE_PREFIX_PATH="$libraries/imath;$libraries/openexr;$libraries/opencolorio;$libraries/tbb;$libraries/fmt;$libraries/jpeg;$libraries/png;$libraries/zstd;$libraries/openjph" \
  -DCMAKE_DISABLE_FIND_PACKAGE_libjpeg-turbo=ON \
  -DJPEG_LIBRARY="$libraries/jpeg/lib/libjpeg.a" -DJPEG_INCLUDE_DIR="$libraries/jpeg/include" -DTIFF_ROOT="$work/tiff-install" \
  -DBUILD_SHARED_LIBS=ON -DOIIO_BUILD_TOOLS=OFF -DOIIO_BUILD_TESTS=OFF -DBUILD_TESTING=OFF -DUSE_PYTHON=OFF -DUSE_QT=OFF \
  -DBUILD_DOCS=OFF -DINSTALL_DOCS=OFF -DSTOP_ON_WARNING=OFF \
  -DCMAKE_DISABLE_FIND_PACKAGE_Libheif=ON -DCMAKE_DISABLE_FIND_PACKAGE_FFmpeg=ON -DCMAKE_DISABLE_FIND_PACKAGE_LibRaw=ON \
  -DCMAKE_DISABLE_FIND_PACKAGE_OpenCV=ON -DCMAKE_DISABLE_FIND_PACKAGE_GIF=ON -DCMAKE_DISABLE_FIND_PACKAGE_WebP=ON \
  -DCMAKE_DISABLE_FIND_PACKAGE_OpenJPEG=ON -DCMAKE_DISABLE_FIND_PACKAGE_JXL=ON -DCMAKE_DISABLE_FIND_PACKAGE_Ptex=ON \
  -DCMAKE_DISABLE_FIND_PACKAGE_OpenVDB=ON -DCMAKE_DISABLE_FIND_PACKAGE_DCMTK=ON -DCMAKE_DISABLE_FIND_PACKAGE_Freetype=ON \
  -DCMAKE_DISABLE_FIND_PACKAGE_BZip2=ON -DCMAKE_DISABLE_FIND_PACKAGE_libuhdr=ON
cmake --build oiio-build --target install
oiio="$bundle/lib/libOpenImageIO.dylib"
oiio_util="$bundle/lib/libOpenImageIO_Util.dylib"
cp oiio-install/lib/libOpenImageIO.3.1.16.dylib "$oiio"
cp oiio-install/lib/libOpenImageIO_Util.3.1.16.dylib "$oiio_util"
chmod u+w "$oiio" "$oiio_util"
install_name_tool -id @rpath/libOpenImageIO.dylib \
  -change @rpath/libOpenImageIO_Util.3.1.dylib @rpath/libOpenImageIO_Util.dylib "$oiio"
install_name_tool -id @rpath/libOpenImageIO_Util.dylib "$oiio_util"
codesign -f -s - "$bundle/libcycles_rs.dylib" "$oiio" "$oiio_util"
cp tiff/LICENSE.md "$bundle/license/libtiff-LICENSE.md"
cp oiio/LICENSE.md "$bundle/license/OpenImageIO-LICENSE.md"
if [ -f oiio-build/deps/Robinmap/LICENSE ]; then
  cp oiio-build/deps/Robinmap/LICENSE "$bundle/license/Robinmap-LICENSE.txt"
fi
nm "$oiio" > "$stage/oiio-symbols"
if grep -qi heif_ "$stage/oiio-symbols"; then
  echo "HEIF symbols still present" >&2
  exit 1
fi
test -f "$bundle/source/kernel/device/metal/kernel.metal"

if [ -d "$install" ]; then
  mv "$install" "$stage/previous"
fi
mv "$bundle" "$install"
# Refresh an existing SDK-free Cargo build when the default bundle appears.
touch "$crate/build.rs"
echo "Cycles bundle ready at $install"
