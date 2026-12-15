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

Time decoding, conversion, upload, composition, readback, and presentation separately. Compare a long-GOP source with an all-intra copy using the same frames and resolution. For multiple sources, track independent trims and cursor memory. For GIF and WebP, measure a cold reverse seek separately from a warm repeat because a miss can replay earlier disposal patches. [Native decoder](../../engine/src/media/native.rs) · [Animation reverse-read measurement](../../engine/src/media/tests.rs) · [Frame delivery contract](../../spec/host-protocol.md)

## Playback against the audio clock

Use [native playback](../../hosts/native/README.md) for presentation and
the [long-GOP workload](../../engine/fixtures/playback/README.md) for
decode under thumbnail, waveform and proxy load. Run idle and loaded
cases. Match the target, audio settings and readiness condition at Play.
Separate open to first picture, open to usable transport and Play to
parked end. Record unfinished background work at Play.

The native [player trial](../../hosts/native/src/player/main.rs) with
`--playback-trial` and `--report` waits for a loaded filmstrip and frame
zero before pressing Space. For cold Play at first usable input, measure
that earlier interaction separately. Record thumbnail readiness and keep
the trigger identical across builds. The [trial report](../../hosts/native/src/player/playback_trial.rs)
counts new movie textures at SDL present return. It distinguishes a
parked last picture from one that arrived during playback.

For a timed range count the authored frames due, distinct movie pictures
presented while playing, late and missed frames, longest hold and gaps
between presentations. Measure audio starvation, drift and holds for
picture separately. Include a cut after a slow frame. Check [clock and
delivery logic](../../engine/src/host/controller.rs) before attributing
a change to the renderer.

An elapsed time close to the authored duration can hide dropped pictures.
A higher picture count can hide a slower clock. Report both and compare
against [ordered full-quality rendering](workloads.md) of the same range.
