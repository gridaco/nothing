# Native development host

The SDL2 player exercises the engine in process with a real window, audio device and input loop. From the repository root, `just demo` opens Signal Atlas. Use `just play PROJECT` for another film or `just inspect PROJECT` to browse its timeline, properties and keyframes in the read-only inspector. [Native build prerequisites](../../engine/README.md#build-and-run)

Running `n4-player` without a project opens the A/V cut test scene. Prepare its inputs with `just fixtures`. [Fixture setup](../../fixtures/README.md#prepare-fixtures)

Drag the ruler to seek. Space plays or pauses, Left and Right step by one frame, and Home and End jump to the endpoints. A saved project edit reloads at the parked frame. F5 or Command-R retries a failed reload.

For playback, seeks and memory under load, use `n4-device` and the [device workloads](../../engine/fixtures/playback/README.md). The [player input loop](src/player/main.rs) owns SDL event handling.
