# Face tracking for character rigs

`ncf-track` is a standalone macOS command-line tool. It uses Apple Vision
to turn the largest face in a picture, video or camera feed into 16 numbers
for a character rig. A receiver can read the JSON and map the Live2D
parameter names to its own controls. The tool runs independently of the
scene format and renderer.

**Running without arguments starts live capture and sends UDP packets.**
Use `--help` to inspect the options or choose a file explicitly for
offline use.

## Build and test

Use macOS 15 or later and a Swift 6.2 or later toolchain with the macOS
SDK. The [Swift package](Package.swift) has no external dependencies.
From the repository root, run the following commands.

```sh
cd bin/face-track
swift build
swift test
bash Tests/check-cli.sh
.build/debug/ncf-track --help
```

The [core tests](Tests/NCFTrackCoreTests/) passed on Apple silicon with
Swift 6.2.3 and macOS 26.6. They use synthetic landmarks and audio to
check mapping, calibration, smoothing, gaps, voice levels and JSON output.
The [command tests](Tests/NCFTrackCLITests/) check mode selection, output
paths and simulated Vision failures without starting capture. The
[CLI checks](Tests/check-cli.sh) exercise help and invalid options in file
mode. The suites do not run face detection, video decoding, hardware
capture or UDP delivery. Live capture remains unverified on hardware.

## Track a file

Continue in this directory and substitute your own input paths.

```sh
.build/debug/ncf-track --image portrait.png
.build/debug/ncf-track --video take.mov --calib-start 0 --calib-end 1 --out take.jsonl
```

A still uses a built-in neutral face and prints one JSON object to stdout.
Use an upright image. The command fails if it cannot find a face.

Video mode reads the first video track and writes one JSON object per
decoded frame. Omit `--out` for stdout. An existing output file is replaced.
The tracker rejects an output path that refers to the input video, including
through a link. The tool processes the whole take before writing, so longer
takes need more memory. Progress and the summary go to stderr. `--debug`
adds face measurements to stderr.

Choose one file mode, `--image` or `--video`. Only `--video` accepts
`--out`, `--calib-start` and `--calib-end`. The tracker checks these options
before requesting device access.

Pick a relaxed pose with open eyes for the calibration window. The default
is the first second. Set the start at or before the end in seconds.
If the window has no usable faces, the tracker uses
up to the first 30 good frames. It estimates the resting mouth from the
frames with the smallest lip gap across the whole take.

## Read the output

Each object contains these numeric fields. Left and right refer to the
character. The default mirrors the performer. Use `--no-mirror` to copy
the performer's sides instead.

| Controls | JSON fields | Range |
| --- | --- | --- |
| Head angles | `ParamAngleX`, `ParamAngleY`, `ParamAngleZ` | −30 to 30 degrees |
| Body angles estimated from the head | `ParamBodyAngleX`, `ParamBodyAngleY`, `ParamBodyAngleZ` | −10 to 10 degrees |
| Eye opening and smile | `ParamEyeLOpen`, `ParamEyeROpen`, `ParamEyeLSmile`, `ParamEyeRSmile` | 0 to 1 |
| Gaze and brow height | `ParamEyeBallX`, `ParamEyeBallY`, `ParamBrowLY`, `ParamBrowRY` | −1 to 1 |
| Mouth opening | `ParamMouthOpenY` | 0 to 1 |
| Mouth shape | `ParamMouthForm` | −1 to 1 |

Video adds `frame` (zero-based index), `time` (presentation timestamp in
seconds) and `tracked` (boolean). Check `tracked` before treating a value
as an observation. A missing face, low confidence or a sudden pose spike
sets it to `false`. The tracker fills gaps before smoothing in both
directions. If the face disappears again during recovery, the tracker
holds the pose reached so far. A video with no usable face still produces
rows with resting values. Audio can still move the mouth. If Vision fails
to process a frame, file mode reports the error and exits without writing
the output.

For video and live capture, the larger of the visual and audio estimates
drives mouth opening. Audio uses sound level, so background noise can open
the mouth. Set `--voice-gate` in dBFS (default −50). Use `--no-voice` for
picture alone or `--voice-only` to drive mouth opening entirely from the
first audio track or microphone. Other controls still use the face.

## Live capture and privacy

Live mode requests camera and microphone access. Use `--no-voice` to skip
the microphone. The tool processes images and audio on the Mac and sends
only the parameter object in each UDP datagram. **The data is unencrypted.**
Keep the default loopback address unless you intend to share the tracking
data with another host. `--print` also writes each object to stdout and
leaves UDP active.

```sh
.build/debug/ncf-track --list-cameras
.build/debug/ncf-track --camera 0 --no-voice --host 127.0.0.1 --port 39540 --rate 60
```

Look into the camera with your eyes open and mouth closed for two seconds.
In an interactive terminal, press `c` to recalibrate or `q` to quit.
The sender repeats the latest values at the requested rate, by default
60 Hz. If the face disappears, it holds the last pose. If Vision fails,
the tracker reports the error once per interruption and retries on the
next frame. Live packets have no timestamp or tracking flag. UDP delivery
and order are not guaranteed.
