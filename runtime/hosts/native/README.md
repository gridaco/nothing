# Native development host

The SDL2 player exercises the engine in process with a real window, audio device and input loop. From `runtime/`, `just demo` opens Route Card. Use `just play PROJECT` for another film or `just inspect PROJECT` to browse its timeline and scene hierarchy. [Native build prerequisites](../../engine/README.md#build-and-run)

Drag the ruler to seek. Space plays or pauses, Left and Right step by one frame, and Home and End jump to the endpoints. A saved project edit reloads at the parked frame. F5 or Command-R retries a failed reload. The [shaders](../../../ncf/spec/filters.md#shaders) of a project run only with `just play PROJECT --allow-shaders`. `nothing-device` takes the same flag.

To exercise real input and playback to completion, run the same native build with the harness flags. The receipt checks stepping, scrubbing, audio clock resume and replay at the default Route Card project.

```sh
review=$(mktemp -d)
hosts/native/Play\ Timeline.command examples/route-card --exercise --report "$review/player.json"
```

For playback, seeks and memory under load, use `nothing-device` and the [device workloads](../../engine/fixtures/playback/README.md). The [player input loop](src/player/main.rs) owns SDL event handling.

## Measure cold Play

Build once from `runtime/` on a Mac with Metal, SDL2 and audio output. Run the
release player in a fresh process with the window visible and leave input
alone until it exits. Use a new report path for every run.

```sh
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
cargo build --locked --release -p nothing-engine --features device-probe,native-decode --bin nothing-player
review=$(mktemp -d)
target/release/nothing-player examples/route-card --inspector --playback-trial \
  --playback-start first-usable --mute-monitor --report "$review/play.json"
```

`first-usable` presses Space once frame zero has been presented, the
filmstrip has started and both transport and audio are ready. The default
`filmstrip` waits for all thumbnails. Use the same trigger, inspector and
audio settings on both builds. Optional `--mute-monitor` silences this
trial's output after mixing and metering. The device callback still runs.
The trial rejects a project reload, another transport action or an early
pause. Keep failed attempts with their logs and repeat the entire pair.
The schema 2 trace includes the opening uploads, each subsequent movie
picture's actual painter, fidelity, image dimensions, target, readback
and diagnostics, plus changes to drawable size. A cached picture has no
new target or readback. Inspect these fields before comparing trials.
The [qualification runner](../../performance/README.md) checks the native
GPU raster profile and preserves interrupted blocks.
See [playback measurements](../../docs/performance/media.md#playback-against-the-audio-clock)
for the report boundaries and comparison procedure.
