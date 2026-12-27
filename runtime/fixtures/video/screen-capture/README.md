# Browser recording

`recording.mp4` preserves an actual Chromium compositor capture. The timestamps and picture changes depend on the browser run. Keep it together with `capture.json` and `witnesses.webp`. The lossless WebP stacks twelve original 640 × 360 browser pictures vertically. The optional third field in a capture record is its zero-based row in the sheet.

Run `just fixtures` from `runtime/` to build the half-size `draft.generated.mp4` from this recording with its [proxy recipe](draft.mp4.py). Preparation checks every presentation onset and the final hold. For the native seek regressions, use an ffprobe build that reports the original H.264 stream's final frame duration. FFprobe 8.1.3 reports it. FFprobe 7.1.1 omits it.

## Capture a new source

For a new three-minute capture, use Chrome, Node, Playwright, Python with Pillow, and FFmpeg with libx264. Run the following commands after `just fixtures` to make the sample font available. The recorder intercepts a private test origin and serves the local HTML and font. Each click updates the mock application and Chromium supplies the presentation timestamps.

```sh
work=$(mktemp -d)
npm install --prefix "$work" playwright
PLAYWRIGHT_MODULE="$work/node_modules/playwright" node fixtures/video/screen-capture/record.cjs "$work/raw" 180
python3 fixtures/video/screen-capture/package.py "$work/raw" "$work/candidate"
python3 fixtures/video/screen-capture/make_proxy.py "$work/candidate/recording.mp4" "$work/candidate/draft.generated.mp4"
```

## Check seeking

The [film](composition.timeline) places two parts of the recording. The [seek check](check.py) asks for its frames out of order, most of them right at a change in the browser or one frame before it. It reads the painted barcode at every requested frame and compares witness RGB values. Run it from `runtime/`.

```sh
just host-native
python3 fixtures/video/screen-capture/check.py target/debug/nothing
```

For a new capture, copy the film beside it and add `--fixture "$work/candidate"`. Review those results before replacing the captured inputs.
