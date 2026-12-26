# Numbered A/V cut

This original CC0 control checks picture selection and sample-accurate sound across a cut. The [picture recipe](scope.mkv.py) draws 330 numbered 640 × 360 pictures at 30 fps. The [tone](lead.flac.py) and [sync cue](cues.flac.py) recipes synthesize stereo 48 kHz stems. The Matroska movie uses lossless ZMBV for the changing oscilloscope trace and barcode. FLAC preserves both channels of each 16-bit stem.

The [film](composition.timeline) uses source frames 12–161 and 180–329. The right-channel chirps line up with one-frame flashes at timeline frames 24, 150 and 267. The left-channel tone begins before the cut and continues across it. Both stems open with one frame of silence that the film leaves out, so a wrong in-point puts the sound out of step. The [export check](check.py) decodes every delivered frame, checks the barcode, timestamps and neutral patch, and correlates the soundtrack against the source stems.

The media also serve the engine's tests. From `runtime/`, with FFmpeg, NumPy and Pillow available, prepare the sources, build `nothing` and verify the export.

```sh
work=$(mktemp -d)
just fixtures
just host-native
target/debug/nothing export fixtures/video/av-cut --out "$work/movie.mp4" > "$work/export.json"
python3 fixtures/video/av-cut/check.py "$work/movie.mp4" \
    --preview-cli target/debug/nothing --report "$work/export.json"
```

The three recipes create `scope.generated.mkv`, `lead.generated.flac` and `cues.generated.flac`. The film and cue expectations are kept as source. [CC0 terms](../../../LICENSES/CC0-1.0.txt)
