# Redistributing the N4 native runtime

The macOS arm64, Linux x64 GNU, and Windows x64 npm packages include the N4
worker, LGPL FFmpeg libraries and playback tools, and a standalone MP4 export
helper. The helper is `native/ffmpeg-n4-export` (`.exe` on Windows). N4 runs it
as a separate command-line program with raw video, PCM audio, and an MP4 output.
The helper statically links libx264, so the combined executable is distributed
under GPL version 2 or later. The worker continues to link the LGPL FFmpeg
libraries. [FFmpeg licensing](https://ffmpeg.org/legal.html) · [x264 licensing](https://www.videolan.org/developers/x264.html) · [GNU GPL aggregation FAQ](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation)

Each native npm tarball includes `THIRD_PARTY_NOTICES.md` and the exact FFmpeg
and x264 source archives, license texts, input pins, and build recipes under
`third-party/`. These files identify the corresponding source for the shipped
binary, including the scripts that configure, compile, and stage the helper.
If you repackage the runtime in a downstream installer, preserve the component
notices and license texts and provide the complete corresponding source and
scripts for the binaries you actually ship. The simplest arrangement is to
include those files in the installer or make them available alongside it at the
same download location. Include any downstream modifications and keep the
licenses' redistribution rights intact in installer terms. [GPLv2 sections 3, 6, and 7](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)

H.264/AVC and AAC can carry separate patent obligations. The software licenses
and included source do not establish patent coverage for a particular publisher,
installer, or territory. Check the rights for distributing an encoder and for
embedding it in an end-user product. The AVC pool lists product- and volume-based
terms, and the AAC pool distinguishes an end-user product from a codec
implementation supplied as a component. Confirm that any applicable terms are
compatible with onward distribution under the GPL before distributing the
helper. [Via LA AVC program](https://www.via-la.com/licensing-programs/avc-h-264/) · [Via LA AAC program](https://www.via-la.com/licensing-programs/aac/)

The release workflow accepts `verification_only: true` for a build-only run.
It builds and verifies the npm tarballs on each native runner and leaves the
tarballs on the runners. A normal build-only run also assembles downloadable
tarballs. The tagged workflow rebuilds and verifies the packages before its npm
publish job. [N4 release workflow](../../.github/workflows/release.yml)
