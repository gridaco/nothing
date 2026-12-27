# Media and playback

## Samples and seeks

For a direct movie picture requested through the editor, the validated video
index supplies both the source extent and the render sample. Picture requests
skip soundtrack decoding. An unchanged source keeps its index across draft
edits and can supply its measured extent to placement in the same session.
Measure the first picture separately from later samples of the same movie,
including when the requested output size changes.

Use the [VFR and proxy fixture](../../fixtures/video/screen-capture/README.md)
to compare source IDs to its independent barcode and an independent
decode. Measure first visits and revisits separately. Include distant
jumps, a reverse step around a keyframe and requests beyond cache capacity.

## Decode and presentation

Time decoding, conversion, upload, composition, readback, and presentation separately. Measure the conversion with a movie of each kind. Most of them [leave the decoder as they are stored](../../engine/src/media/movie.rs), and [the graphics card](../../engine/paint/wgpu/src/video.rs) finds out their colors. FFmpeg converts all others on the processor, and those that are asked for in another size. Compare a long-GOP source with an all-intra copy using the same frames and resolution. For multiple sources, track independent trims and cursor memory. For GIF and WebP, measure a cold reverse seek separately from a warm repeat because a miss can replay earlier disposal patches. [Native decoder](../../engine/src/media/native.rs) · [Animation reverse-read measurement](../../engine/src/media/tests.rs) · [Frame delivery contract](../../spec/host-protocol.md)

## Playback against the audio clock

Use [native playback](../../hosts/native/README.md) for presentation and
the [long-GOP workload](../../engine/fixtures/playback/README.md) for
decode under thumbnail, waveform and proxy load. Run idle and loaded
cases. Match the target, audio settings and readiness condition at Play.
Separate open to first picture, open to usable transport and Play to
parked end. Record unfinished background work at Play.

Run the [release player trial](../../hosts/native/README.md#measure-cold-play)
in a new process without preparatory frame requests. Record disk and driver
cache conditions. Use `--playback-start first-usable` for cold Play. Waiting
for the filmstrip lets background work finish before Play and measures a
different experience. Check `playback_trace.trigger`, `thumbnails_at_play`
and `thumbnails_expected` in every report. The top-level thumbnail count
is measured at exit. A fast filmstrip can finish before either trigger.

Read `project_open_to_first_picture_ms` from the report and
`project_open_to_play_ms` from its trace. The latter includes the chosen
wait. The [trace](../../hosts/native/src/player/playback_trial.rs) counts
new movie textures at SDL present return. Sum `presented_during_play`,
`within_audio_slot` and `by_wall_deadline` across shots separately. The
last two use the callback clock and elapsed time from the first Play
picture respectively. A parked last picture cannot earn presentation credit.

For a timed range count the authored frames due, distinct movie pictures
presented while playing, late and missed frames, longest hold and gaps
between presentations. Measure audio starvation, drift and holds for
picture separately. A repeat upload of the same address continues its
hold until the next distinct address or trial end. Use the player's own
delivery records to check for recovery or fidelity changes, including
during opening. A separate Strict run only describes its own renderer.
When `audio.silent_mix` is true, permitted silence advances the clock
without reading PCM. Compare `audio.delivered_sample_frames` to the authored
48 kHz duration. `audio.starved_sample_frames` counts permitted mix frames
missing at the callback. `picture_hold_audio_samples` counts intentional
waits for picture. Neither counts padding past the end. Include a cut
after a slow frame. Check [clock and
delivery logic](../../engine/src/host/controller.rs) before attributing
a change to the renderer.

An elapsed time close to the authored duration can hide dropped pictures.
A higher picture count can hide a slower clock. Report both and compare
against [ordered full-quality rendering](workloads.md) of the same range.
