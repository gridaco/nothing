# Design precedents for the timeline, media sources and effects

The syntax measurements describe exploratory documents. Signal Atlas (`39af076a:examples/signal-atlas/composition.timeline`) shows the row grammar accepted by the contributor build.

Design direction for review, November 24, 2026. The canonical artifact is an editable text production document. The desktop editor, CLI and SDK read the same document. An author can search it, edit a trim with ordinary text tools and reopen the result. Code supplies new source and effect behavior when a declaration needs an implementation. The public syntax remains provisional.

Three precedents answer different questions. **OpenTimelineIO (OTIO)** describes an editorial cut. **MLT** evaluates compositions assembled from media services. **OpenFX** specifies how a host and an image-effect plug-in interact. We intend to mirror the concepts below wherever they preserve an edit or make a new source behave predictably. A file adapter, an executable MLT project and a binary plug-in host are separate interoperability decisions. The [technical research](technical-research.md) covers the wider design.

## OTIO for the editorial model

OTIO's native timeline contains references to media and information about how to cut it. Adobe ships OTIO import/export in Premiere. A cut that can continue in another editor is a concrete reason to support the format at an exchange boundary. [OTIO overview](https://github.com/AcademySoftwareFoundation/OpenTimelineIO) · [Premiere release notes](https://helpx.adobe.com/premiere/desktop/whats-new/release-notes.html)

| Concept to mirror                           | How we would apply it                                                                                                                                                                                                                                                                                                                                                              |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Source reference and placed clip            | Give two uses of the same source distinct clip identities, trims and placement. A source can identify a file, an image sequence or a generator. If the source is missing, preserve the reference and the edit so the user can relink it.                                                                                                                                           |
| Rate-aware time and named coordinate spaces | Carry a rate or time base with a time value. Distinguish the available range of the media, the portion selected by a clip, the range the clip occupies in its parent, and any extra material visible during a transition. Preserve a nonzero source start. For variable-frame-rate footage the decoder must resolve source presentation timestamps.                                |
| Range endpoints                             | Use start and duration and document an exclusive end for our calculations. At one frame rate, start 10 and duration 3 select frames 10, 11 and 12. An adjacent clip can begin at 13.                                                                                                                                                                                               |
| Sequence, layers and gaps                   | A track orders children in time. A stack combines children over the same span. Preserve explicit stacking order and intentional empty time. A gap lets lower picture show through. A deliberately black graphic draws black.                                                                                                                                                       |
| Nested compositions and trims               | An inner track or stack can occupy one slot in its parent and expose a trimmed portion of its contents. Extending that outer trim can reveal more of the inner edit. For repeated intros, our proposed named composition can also have several referencing instances with independent trims. Inline nesting alone says nothing about whether editing one intro changes the others. |
| Transitions, retimes, markers and metadata  | Represent a transition's two sides and required source handles. Represent a speed change or freeze through an explicit time mapping. Attach a marker or range to the object whose timing it follows. Give extension metadata a namespace when preserving it across a handoff. Coverage for each receiving application needs testing.                                               |

A timeline may also carry a global start time. Preserve its timecode origin when the destination can express it. Keep a local frame offset of zero distinct from a programme that starts at timecode 01:00:00:00. In our model, a frame rate such as 30000/1001 should retain its ratio across saves and conversions. [OTIO serialized timeline](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-serialized-schema.html)

The OTIO `Track`, `Stack`, `Clip`, `Gap`, `Transition`, `Marker`, media-reference and time-effect schemas are useful test cases when reviewing our design. Its serialized class names and object layout are choices for an OTIO adapter. A shared compound-clip definition is an additional product decision. Final Cut's edits to a parent compound clip illustrate what its instances should do if we choose that behavior. [OTIO timeline structure](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-timeline-structure.html) · [Time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html) · [Serialized schemas](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-serialized-schema.html) · [Final Cut compound clips](https://support.apple.com/nl-nl/guide/final-cut-pro/verca9e8672/12.3/mac/15.6)

### An asymmetric dissolve as a reference case

OTIO 0.18.1's track implementation computes a child's start by adding the durations of preceding non-overlapping children. For a transition it subtracts its incoming offset from that cut position. Its handle calculation uses different offsets for the tail of the outgoing clip and the head of the incoming clip. This is a compact check on the meanings of three Nothing times. [OTIO track implementation](https://github.com/AcademySoftwareFoundation/OpenTimelineIO/blob/v0.18.1/src/opentimelineio/track.cpp#L47-L85) · [Handle calculation](https://github.com/AcademySoftwareFoundation/OpenTimelineIO/blob/v0.18.1/src/opentimelineio/track.cpp#L139-L154) · [OTIO time ranges](https://opentimelineio.readthedocs.io/en/v0.18.1/tutorials/time-ranges.html)

At 24 fps, trim A to source frames [110,120) and B to [210,218). The cut lies at inner frame 10. A dissolve with an in-offset of 2 and out-offset of 3 occupies [8,13). At frame 8 it needs A118 and B208. At frame 10 it needs A120 and B210. At frame 13 only B213 contributes. An instance of the inner section [4,16) beginning at episode frame 100 places the same dissolve at [104,109). Changing the spelling or organization of the fixture should leave these requests intact.

**Upstream check, November 24, 2026.** Ran this case with the upstream OTIO 0.18.1 Python wheel in an isolated temporary directory. Using a 100-frame gap followed by the trimmed inner track, `transition.range_in_parent()` gave [8,13) and `inner.transformed_time_range(range, outer)` gave [104,109). The clips' `visible_range()` results were A [110,123) and B [208,218). At the inner cut, `inner.transformed_time()` mapped frame 10 to A120 and B210. At inner frame 13, A123 is already outside A's visible range. These values supply an independent expected result for a native evaluator test.

Nothing needs a native comparison against the asymmetric case, real-file interchange, variable-frame-rate decode accuracy and NLE round trips before claiming compatibility.

## MLT for the media runtime

| Concept to mirror                                 | How we would apply it                                                                                                                                                                                                                                                                                    |
| ------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Producer, cut and consumer                        | A source supplies media. A clip selects and maps its time. A preview or export consumer drives evaluation. With fixed inputs and settings, picture has the conceptual contract `frame(source_time)`. For audio, request a sample range so a cut can be mixed accurately across a picture-frame boundary. |
| Seeking with private execution state              | A provider may decode ahead, replay from an earlier point, use checkpoints or return an approved render. Let the host schedule requests by playback, scrub and export needs. Returning to a marked time must reproduce the same full-quality frame, including after a fresh open.                        |
| Playlists and multitrack composition as producers | MLT can feed the result of a playlist or multitrack tractor into another edit. A document-defined nested timeline, a decoded movie and an externally generated shot should likewise be placeable through the same source contract.                                                                       |
| Filters, transitions and attachment scope         | Order the effects on each source, use or composition. Adjusting ink on one chart instance affects that use. Filtering a composited group sees its children together. A two-input transition receives both sides of the edit.                                                                             |
| A declarative graph of services                   | A file can describe sources, uses, parameters and connections and leave execution to the engine. Our stable IDs and editable text should survive a GUI save and a subsequent file patch. Python can implement a new producer, or inspect and validate an existing production.                            |

MLT's producer API exposes seeking and its XML uses inclusive in/out frame positions. The three frames above map to `in="10" out="12"`. We can keep a different internal representation and perform the conversion at the boundary. MLT XML, its service identifiers, native plug-ins and callbacks belong to MLT integrations. For example, Kdenlive adds its own editing metadata to MLT project files. A successful render of such a file establishes less than an editable round trip. [MLT architecture](https://mltframework.org/docs/framework/) · [MLT XML examples](https://www.mltframework.org/docs/mltxml/) · [Producer playtime calculation](https://github.com/mltframework/mlt/blob/master/src/framework/mlt_producer.c) · [Kdenlive project files](https://docs.kdenlive.org/en/project_and_asset_management/file_management/project_files.html)

**Editor-owned behavior.** The host can obtain a thumbnail by asking for a reduced-size frame. A provider may supply a cheaper thumbnail or poster as an optimization. The timeline retains the clip's identity, trim and placement while a slow source renders or a provider is unavailable. A Blender scene can publish an approved render for playback. Changing a camera or regenerating the scene requires its provider and source assets. These are proposals for our host.

## OpenFX for the image-effect boundary

| Concept to mirror                           | How we would apply it                                                                                                                                                                                                                                                                                                                             |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Effect contexts and named inputs            | A generator can create a picture from parameters, a filter processes a source image, and a transition blends two inputs using progress. A matte or grain image may be another declared input. Separate required inputs from optional ones so wiring remains inspectable.                                                                          |
| Plug-in describes, host owns controls       | The definition declares names, types, defaults and which parameters can animate. The host handles inspection, persistence, keyframes and undo. Ship an outline or dry-ink filter through this same contract. The project records an ordered reference and parameter values, without an effect-specific document type or per-effect version field. |
| Time, render scale and image interpretation | Supply explicit request time, scale and image area, plus the supported pixel components, precision and alpha convention. Our compositor also defines the working color space and conversion at each boundary. Compare full-quality preview and export with matching settings.                                                                     |
| Output bounds and input regions             | Distinguish where the effect can write (region of definition) from what it needs to read for a requested output rectangle (region of interest). An outer outline expands the output. A blur can need input pixels beyond a tile edge. A full-frame implementation can establish correctness before tiling.                                        |
| Temporal dependencies and identity          | A motion effect may need neighboring samples to render one frame. A neutral filter can report that its output equals an input. The host can use declared inputs, parameter changes and request time to schedule work and reuse results.                                                                                                           |

An OpenFX _clip_ is a named image input or output on an effect instance. In our editor, _clip_ means a timed placement of a source. A custom transition can sample two inputs while the parent track continues to own the two editorial placements. [OpenFX image-effect contexts](https://openfx.readthedocs.io/en/latest/Reference/ofxImageEffectContexts.html)

Study OpenFX's optional capabilities, concurrency rules, sequence-render lifecycle and acceleration interfaces when a real effect calls for them. A small WGSL compositor trial can test the image contract independently of the eventual public language. Hosting third-party OpenFX binaries would require implementing the corresponding ABI, suites, actions and supported contexts and exercising actual plug-ins. The reference applies to image effects. The production's timeline, audio mixer and custom clip lifecycle have their own contracts. [OpenFX contexts](https://openfx.readthedocs.io/en/latest/Reference/ofxImageEffectContexts.html) · [Parameters](https://openfx.readthedocs.io/en/latest/Reference/ofxParameter.html) · [Image-effect actions](https://openfx.readthedocs.io/en/latest/Reference/ofxImageEffectActions.html)

## Moving clips in Final Cut Pro and Blender

Checked November 29, 2026 against Apple's Final Cut Pro User Guide and Blender's 5.2 manual and sequencer source. Nothing's V1 forbids gaps, which makes it Final Cut's primary storyline. Blender has no base track.

| Question | Final Cut Pro | Blender sequencer |
| --- | --- | --- |
| Drag a clip past another | The primary storyline reorders and ripples. No gap is left. | By default nothing else moves. On release the strip lands in the nearest free space (Shuffle). Overwrite trims or splits what it covers. Expand pushes every strip to the right on all channels as one group. |
| What rides along | Connected clips move with the primary clip they are attached to when it is moved, trimmed or deleted. Holding the grave accent key leaves them at their exact time. | Nothing. Connect Strips selects strips together and is not consulted when moving. A meta strip moves its children as one strip. |
| Content of a moved clip | Moves with the clip. | Moves with the strip. Slip Strip Contents is a separate tool. |

Nothing mirrors the primary storyline for V1: [a drag reorders the shots](../../../spec/editor-session.md#history-and-writeback). Root V2 and A1 rows stay in film time, which is Final Cut with the connection overridden and Blender's default. Final Cut's connection is explicit and can be moved to another clip. Deriving it from where an overlay starts would attach a music bed to the first shot, and an overlay that leads its shot by a few frames to the shot before. A connection therefore needs its own spelling in the master before riders can travel. [Arrange clips](https://support.apple.com/guide/final-cut-pro/arrange-clips-in-the-timeline-verc147f195/mac) · [Connect clips](https://support.apple.com/guide/final-cut-pro/connect-clips-ver7a77ef9e/mac) · [Blender strip editing](https://docs.blender.org/manual/en/5.2/video_editing/edit/montage/editing.html) · [Blender strip transform source](https://projects.blender.org/blender/blender/src/branch/blender-v5.2-release/source/blender/sequencer/intern/strip_transform.cc)

## Where a clip's in-point lives

Checked November 30, 2026 against the primary documents of fourteen formats and data models. Each stores the offset into the source on the use. None stores it on the thing being used.

| Family | Format | Field on the use |
| --- | --- | --- |
| Editorial interchange | OpenTimelineIO | `Clip.source_range` |
| | Final Cut Pro XML | `start` on `clip`, `asset-clip` and `ref-clip` |
| | Final Cut Pro 7 and Premiere XML | `in` on `clipitem` |
| | CMX3600 EDL | Source IN of each event |
| Mastering and exchange | AAF | `SourceClip::StartTime` |
| | IMF and DCP composition playlists | `EntryPoint` on the resource |
| | QuickTime and ISO base media edit list | `media_time`, on the track |
| | MLT XML | `in` on a playlist `entry` |
| | Matroska ordered chapters | `ChapterTimeStart` |
| Scene and motion | OpenUSD | layer offset on the reference or sublayer arc |
| | Lottie | `st` on the precomposition layer |
| | SMIL | `clipBegin` |
| Editor data models | After Effects | `startTime` and `inPoint` on the layer |
| | Blender | handle offset and content trim on the strip |

The definition declares its own extent and at most a zero point: OTIO's `available_range`, the asset's `start` in Final Cut Pro XML, AAF's slot `Origin`. A nested timeline is trimmed the same way, at its use: `source_range` on a nested OTIO track, `start` on a `ref-clip`, `st` on a Lottie precomposition layer. The use's value is counted in the definition's own time, as an integer at a declared rational rate. The mapping is an offset plus a scale, so speed belongs to the use as well. The formats differ on whether position in the parent is stored (Final Cut Pro XML, EDL) or follows from order and gaps (OTIO, AAF, IMF, MLT). Nothing stores it.

Nothing therefore takes an `in <frames>` on the master row and keeps a footage or sound detail's own starting point as the zero point beneath it. [Timeline in-point](../../../../timeline/spec/README.md#in-point) The ISO field names come from a secondary source because that specification is not public. How Final Cut Pro and After Effects combine a use's start with the definition's is read from their examples. [OTIO time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html) · [FCPXML timing attributes](https://developer.apple.com/documentation/professional-video-applications/timing-attributes) · [AAF object specification](https://static.amwa.tv/ms-01-aaf-object-spec.pdf) · [IMF composition playlist](https://pub.smpte.org/doc/st2067-3/20160518-pub/st2067-3-2016.pdf) · [QuickTime edit list](https://developer.apple.com/documentation/quicktime-file-format/edit_list_atom) · [MLT XML](https://www.mltframework.org/docs/mltxml/) · [OpenUSD time and layer offsets](https://openusd.org/release/user_guides/time_and_animated_values.html) · [Lottie layers](https://lottie.github.io/lottie-spec/latest/specs/layers/)

## Evidence that would change a compatibility claim

These cases give the existing [PoC gates](poc-gates.md) editorial and rendering examples. A claim about another application needs a test through that application.

1. **Text and time.** Put two different trims of one numbered source around a gap. Change one trim in the GUI, inspect the text diff, patch the other trim externally, then reload and scrub the cut. Confirm identities, the first and last included frames, and an independently timed audio cue. An invalid patch or conflicting unsaved edit must leave the last valid production recoverable.
2. **Nesting and reuse.** Use the same named intro twice with different outer trims. Edit its title once and check both occurrences. Edit an inline copy and check that only that occurrence changes. The before/after document should explain the difference.
3. **Editorial handoff.** Export a supported subset to OTIO and open it in a named version of Premiere or Resolve. Verify clip order, source identity, trim endpoints, handles and sync against a cue sheet. For a Blender clip, reference its approved render and map its frame origin to the intended cut. Report whether the receiver can trim that render and which source controls survive. Record anything baked or omitted.
4. **Effect and runtime.** Request a custom shot forward, backward and by direct seek. Apply one dry-ink definition to a graphic, footage and a mixed group. Compare the approved preview with the pre-encode export. An MLT interoperability claim would additionally need a real MLT project and identified services. An OpenFX hosting claim would need a named plug-in, host platform and exercised capabilities.

Codec and container names describe a separate delivery promise. For example, an H.264/AAC MP4 export is judged by its encoded streams, timestamps, metadata and playback in an independent decoder. Similarity to an OTIO timeline, MLT graph or OpenFX effect descriptor gives no evidence about that file.

## Tracks, gaps and overlaps

The first reader allowed one overlay lane and one sound lane, required V1 to cover the film without a gap, and ended every overlay and sound inside the picture. None of that is how editors or interchange formats work, so the format now follows them. This section records what they do. It is written from the tools' documented behavior and has not been re-checked against each manual.

| Question | Premiere, Resolve, Avid | Blender | Kdenlive | Final Cut Pro | Formats |
| --- | --- | --- | --- | --- | --- |
| Several video and sound tracks | Yes, numbered, higher video on top | Yes, channels | Yes | Lanes above and below the storyline | Tracks in OTIO, AAF, MLT. Lanes in FCPXML |
| Two clips on the same frames of one track | No | No | No | No | No. A crossfade is a transition item between two adjacent clips |
| A gap on a track | Yes, shown black or silent | Yes | Yes | An explicit gap clip | OTIO `Gap`, FCPXML `gap`, AAF filler, MLT `blank` |
| A drop onto an occupied span | Overwrites, or pushes later clips with a modifier | "Shuffle" moves the strip to free space. "Overwrite" and "Expand" are options | Refused in normal mode | The storyline inserts and ripples. A connected clip moves to another lane | Not a format question |

What Nothing takes from this:

- **Tracks.** `V2` and up are overlays and `A1` and up are sound. A higher video track paints over a lower one.
- **Track switches.** Premiere and Resolve give every track a switch, an eye for video and a mute for sound. The state is saved with the project and a track that is off is left out of the export. Nothing writes it as `track V3 off` in the index. Final Cut Pro has no tracks and disables single clips instead. A solo in those tools is for monitoring.
- **Gaps.** A stretch no V1 row covers is black. Nothing rows carry explicit intervals, so a gap needs no row of its own. The sequential formats need a gap item because they derive each position from the order.
- **Length.** A composition is as long as its longest track, as a sequence is in a track editor.
- **A slide onto a taken span lands on the nearest free track of its kind.** This is Final Cut Pro's behavior for connected clips and close to Blender's default. It never destroys a clip, which the overwrite of Premiere and Resolve does.
- **A reordered shot leaves the gaps in their place in the order**, as a gap clip stays in Final Cut Pro's storyline.

## Trimming a shot

Three edits exist for the edge of a clip.

| Edit | What moves |
| --- | --- |
| Plain trim | Only the clip's edge. A shorter clip leaves a gap. |
| Ripple | The clip's edge, and everything after it by the same amount. |
| Roll | The cut between two clips: one gets longer and the other shorter. |

Editors differ in which one the pointer tool does. Two manuals could be read on November 29, 2026. The others would not load, so their rows are from memory.

| Editor | Pointer tool on an edge | Roll | Source |
| --- | --- | --- | --- |
| Final Cut Pro | Ripple: the change "ripples outward, moving all subsequent clips" | Trim tool, on the centre of the edit point | Read |
| Kdenlive | Plain trim. Ripple is a separate tool that shifts "following clips in the track" | No roll tool listed | Read |
| Premiere Pro | Plain trim. Ripple and roll are separate tools or a modifier | Rolling Edit tool | Memory |
| DaVinci Resolve | Plain trim in Selection mode, ripple in Trim mode | Centre of the cut | Memory |
| Blender | Plain trim | None | Memory |
| Avid | Trim mode opens on a cut as a roll | Default in trim mode | Memory |

So there are two schools. Track editors trim by default and make a ripple the deliberate act. Magnetic editors ripple by default and make a gap the deliberate act. Roll is easy to reach where it is the centre of the cut.

Nothing has all three in the engine and lets the host choose. The request names its mode. The kit holds the choice as an editing model, and ships one for each school. Its harness uses the magnetic one, because V1 already closes up when shots are reordered.

A ripple has to say what happens to clips on other tracks. Final Cut Pro's guide answers for connected clips: they are "connected to the primary storyline at their first frame", and when storyline clips are rippled, clips connected to them are "moved or deleted along with" them. Nothing has no stored connection, so it reads the same rule from the rows: an overlay or a sound belongs to the shot under its first frame. One that starts on a later shot moves with the film. One that starts on the trimmed shot stays with its picture. One that would run into a row that stayed lands on a free track, as a connected clip takes another lane.

What Premiere and Resolve do with a clip on another track that spans a rippled edge could not be read and is not mirrored. Final Cut Pro's grave accent key, which holds connected clips in place during an edit, is not built: Nothing's ripple always carries them, and its reorder never does.

[Extend or shorten clips](https://support.apple.com/guide/final-cut-pro/extend-or-shorten-clips-ver9847ec25/mac) · [Connect clips](https://support.apple.com/guide/final-cut-pro/connect-clips-ver7a77ef9e/mac) · [Make roll edits](https://support.apple.com/guide/final-cut-pro/make-roll-edits-ver1632d9ae/mac) · [Kdenlive editing](https://docs.kdenlive.org/en/cutting_and_assembling/editing.html)
