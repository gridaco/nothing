# Native development host

The SDL2 player exercises the engine in process with a real window, audio device and input loop. From `n4/`, `just demo` opens Route Card. Use `just play PROJECT` for another film or `just inspect PROJECT` to browse its timeline and scene hierarchy. [Native build prerequisites](../../engine/README.md#build-and-run)

Drag the ruler to seek. Space plays or pauses, Left and Right step by one frame, and Home and End jump to the endpoints. A saved project edit reloads at the parked frame. F5 or Command-R retries a failed reload.

To exercise real input and playback to completion, run the same native build with the harness flags. The receipt checks stepping, scrubbing, audio clock resume and replay at the default Route Card project.

```sh
review=$(mktemp -d)
hosts/native/Play\ Timeline.command examples/route-card --exercise --report "$review/player.json"
```

For playback, seeks and memory under load, use `n4-device` and the [device workloads](../../engine/fixtures/playback/README.md). The [player input loop](src/player/main.rs) owns SDL event handling.
