# Redistributing the Nothing native runtime

The Nothing native packages for macOS arm64, Linux x64 GNU, and Windows x64 include
an FFmpeg executable built with x264 for H.264/AAC MP4 export. The accompanying
third-party notices identify the licenses and where to find the corresponding
source and build instructions. Gridaco grants no license to third-party codec
patents. Additional licensing requirements may apply depending on use and
jurisdiction. [FFmpeg licensing](https://ffmpeg.org/legal.html)

## Apple silicon 3D renderer

The macOS arm64 package carries [N3](../adapters/n3/README.md), the
OpenUSD reader and its schema files. The packager extracts selected
libraries and notices from [pinned conda-forge archives](../tools/release/openusd-macos.json).
It copies each runtime dependency into `native/sdk/`, rewrites install
names and checks the relocated files. The package inventory lists their
digests. Archive pins and dependency notices are in `third-party/openusd/`.
The renderer and its shader notices are in `third-party/rust/cargo/n3-render@0.1.0/`.
No Conda installation, Python environment or Cycles bundle is needed to render.

## What the packages contain

The existing playback runtime already ships LGPL FFmpeg libraries and tools
with H.264 and AAC decoding. MP4 export adds the separate
`native/ffmpeg-nothing-export` executable (`.exe` on Windows). The worker and CLI
supply it with raw video and PCM audio. The helper links libx264 statically and is
distributed under GPL version 2 or later. Remotion publishes a similar
FFmpeg packaging model with public build sources and a separate codec patent
notice. [x264 licensing](https://www.videolan.org/developers/x264.html) · [GNU GPL aggregation FAQ](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation) · [Remotion FFmpeg licensing](https://www.remotion.dev/docs/miscellaneous/ffmpeg-license) · [Remotion codec patent FAQ](https://www.remotion.dev/docs/license/faq#does-a-remotion-license-cover-codec-patent-fees)

## Source and notices for installers

Start with the exact version of the native npm tarball used by your installer.
Copy `native/` together so the worker, CLI, media tools, and runtime metadata
keep their relative paths.
Keep `THIRD_PARTY_NOTICES.md`, the root `LICENSE`, and the applicable license
texts and notices in `third-party/`. For the encoder, the corresponding
materials include both source archives in `third-party/ffmpeg/` and
`third-party/x264/`, the `ffmpeg.json` and `x264.json` pins, and
`build-export-helper.sh`. `third-party/native-sources.json` records their source
archive checksums. Keep `third-party/build-native-deps.sh` and the FFmpeg
materials for the shared playback build as well.

Carry these files with the installer or offer equivalent access to the matching
source and build files at the same download location. Point the installer’s
notices to that versioned download if you publish it separately. Include any
patches and modified build or installation scripts if you rebuild the helper,
and preserve the component licenses' redistribution rights in installer terms.
[GNU GPLv2 sections 3, 6, and 7](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)

To rebuild just the helper, install Python, GNU Make, pkg-config and the
platform compiler. Use Xcode command-line tools on macOS, Clang and NASM on
Linux, or Bash from MSYS2 in a native MSVC x64 environment on Windows. On
Windows set `MSYS2_PATH_TYPE=inherit` and set `NOTHING_MSVC_BIN` to the directory
containing MSVC's `link.exe`, as in the release workflow. With `runtime_package`
set to the absolute path of the unpacked npm `package` directory, run this in
Bash.

```sh
work=$(mktemp -d)
mkdir "$work/source"
tar -xf "$runtime_package"/third-party/ffmpeg/ffmpeg-*.tar.xz -C "$work/source"
tar -xf "$runtime_package"/third-party/x264/x264_*.orig.tar.xz -C "$work/source"
bash "$runtime_package/third-party/build-export-helper.sh" \
  "$work/source" "$work/build" "$work/install" 4
```

The executable is in `install/bin` under the work directory. The macOS npm
packaging step applies an ad hoc signature to the staged executable.
[Release workflow](../../.github/workflows/release.yml)

## Published codec patent terms

- Via LA lists AVC codec terms for PC software products sold to end users or
  OEMs. It counts an encoder, a decoder, or a product containing both as a
  unit. Its first 100,000 units per annual reset are a zero-royalty tier under
  the portfolio license for one entity in an affiliated group. Via LA says
  the agreement governs. The fee table leaves the treatment and reporting of
  free npm downloads open.
  [AVC license fees and FAQ](https://www.via-la.com/licensing-programs/avc-h-264/)
- Via LA includes AAC-LC in its AAC program. Its FAQ describes coverage for a
  licensee’s end-user encoder and decoder products sold directly or through
  distribution. It describes an implementation supplied as a component as
  outside that end-user coverage. Under the program, the party incorporating
  the component into an end-user product needs its own license for that
  product. [AAC FAQ](https://www.via-la.com/licensing-programs/aac/#faqs)

Evaluate the distribution that actually supplies the codec. The npm selector
and editor SDK are JavaScript packages. The selector installs the matching
native package, which supplies the native worker, CLI, and export helper.
The current packages contain the `nothing-host` worker and `nothing` CLI.
For a previous release, use the notices and corresponding source from
its exact tarball.
A desktop installer that bundles the native runtime also supplies the encoder.
The public fee summaries describe the pool programs. Product classification,
covered acts and territories, and any rights available for onward distribution
depend on applicable terms and the distribution in question.

The release workflow accepts `verification_only: true` for a build-only run.
It builds and verifies the npm tarballs on each native runner and leaves the
tarballs on the runners. The workflow compares the three manifests,
including both shared package hashes. A normal build-only run transfers,
rehashes and assembles downloadable tarballs. The tagged workflow rebuilds and verifies the packages before its npm
publish job. [Release workflow](../../.github/workflows/release.yml)

The selector reads its release metadata from the
[libnothing manifest template](../../sdk/js/package.json).
The editor SDK and native packages read
[shared npm metadata](../tools/release/npm-metadata.json). The editor SDK takes
its description from the [editor kit manifest](../web/editor-kit/package.json).
