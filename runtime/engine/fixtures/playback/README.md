# Native device workload

The generator writes a project in JSON, as it was before NCF. `nothing` stopped opening those with `0f9e99a9c`, so the device workload and the memory trial need `nothing-device` and `load_cycles` from before that commit. The decoder comparison only needs FFmpeg.

From `runtime/`, create this 120-second workload in a fresh directory with at least 300 MiB available. It needs Python 3.8+, FFmpeg with libx264, ffprobe and the [generated fixture font](../../../fixtures/fonts/README.md). The generator uses Nothing Grid Sans, synthetic tones and ten seconds of original test patterns repeated over 3,600 distinct 4K timestamps, with closed 75-frame GOPs and B-frames. It writes probe metadata and source hashes beside the project.

```sh
python3 engine/fixtures/playback/prepare.py /tmp/nothing-play-load
LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}" \
    cargo build --locked -p nothing-engine --features device-probe,native-decode --bin nothing-device
python3 engine/fixtures/playback/run.py /tmp/nothing-play-load/project.json \
    --device target/debug/nothing-device --out /tmp/nothing-play-loaded
```

The device probe needs a physical display and audio device. The driver waits for its FFmpeg workers to produce a filmstrip, waveform and proxy before starting the probe. Workers request a new range every two seconds. `load.json` records their outputs and the process tree's RSS sampled with `ps`. External OS workers and independent GPU allocations require separate measurement.

For an unloaded control, add `--unloaded` and use a fresh output directory. `--seconds N` and `--seek-count N` allow shorter debugging runs. The full loaded trial uses 120 seconds and 30 seeks.

## Ten-cycle memory trial

```sh
cargo build --locked -p nothing-engine --features native-decode --example load_cycles
python3 engine/fixtures/playback/cycles.py /tmp/nothing-play-load/project.json \
    --probe target/debug/examples/load_cycles --out /tmp/nothing-cycle-memory.json
```

Each of ten rounds plays 48 frames, scrubs the same headless preview and filmstrip, rejects a stale ticket and consumes the latest results while FFmpeg generates a waveform and proxy. The trial needs the native offscreen compositor and permission to run `ps`. It samples process-tree RSS every 200 ms and at each drained endpoint. It fails above 1.5 GiB peak RSS or 64 MiB growth between the first and tenth drained endpoints.

## Random-access decoder comparison

```sh
python3 engine/fixtures/playback/seek_variants.py /tmp/nothing-play-load/long-gop.mp4 --out /tmp/nothing-seek-variants.json
python3 engine/fixtures/playback/seek_variants.py /tmp/nothing-play-load/long-gop.mp4 \
    --loaded --variants software_4 software_8 --out /tmp/nothing-seek-loaded.json
```

A linear decode establishes reference hashes at 30 locations. At each location, fresh FFmpeg processes seek in a seeded order. Latency ends when the 1080p RGBA picture reaches CPU memory. VideoToolbox needs access to the Mac media device. The loaded software comparison runs the same three background jobs.
