# RFC 0013 — The editorial timeline

**Status — Working proposal, December 1, 2026.** The examples use candidate syntax for `composition.timeline`. The [current contract](../../format/spec/project-format.md) describes the reader. N4 has no released timeline format. We can migrate the development films and replace the reader at cutover. The first major release is the point at which we commit to reading other people's films.

The filename cutover and editorial marker syntax have landed. The editor and headless session can author ruler and placement cues and project child cues through nested windows. The current file contract shows the supported header and placement syntax. [Marker format](../../format/spec/project-format.md#timeline-markers) · [Editor marker contract](../../spec/editor-session.md#marker-views-and-edits)

## What should survive the cutover

A source can be a movie, a sound, a scene, or another timeline. A placement is one use of that source. Trimming an interview or cutting it in half should leave the recording alone. Editing a shared title should reach every use. Nesting a selection and making a shared use independent are deliberate operations.

Keep relative references, half-open ranges, independently openable nested compositions, and the distinction between authored data and a resolved render plan. Revisit the current one-row-per-lane representation and the earlier decisions to use one frame rate throughout and mint IDs on first edit. Today a raw movie on V1 contributes only picture, while a nested timeline on V1 can contribute sound. A writer should be able to tell which outputs will play by reading the placement. [Compositions](0011-compositions.md) · [Authoring model](0012-authoring-model.md#decision-3--the-structure-of-a-film) · [Current media rules](../../format/spec/project-format.md#media-in-a-row) · [Nested audio test](../../engine/tests/index.rs)

## 1. Time, gaps and the sequence end

Keep absolute half-open ranges in the enclosing timeline. Compute each lane's empty intervals from its occupied ranges and the timeline window. A gap selection identifies a lane, range and revision. The desktop and CLI can both inspect a gap, select it or close it. Muted clips still occupy their lanes. A picture gap contributes transparent pixels and an audio gap contributes silence. The composition background and delivery matte determine how empty picture looks. A black card intended to obscure lower tracks is authored picture content.

OTIO concatenates track items. Its explicit `Gap` advances the track's clock and can expose picture from another lane. Absolute endpoints already encode that distance. At interchange, synthesize ordinary OTIO gaps. Importing a gap with meaningful metadata requires preservation or a diagnostic. A future named placeholder with notes or attachments would have a reason to own an ID. [OTIO timeline structure](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-timeline-structure.html)

| Edit | Proposed result |
| --- | --- |
| Author a timeline without a duration | Follow the last routed component end, including muted material and an audio tail. An empty timeline has length zero and can be edited. |
| Set `duration 144f` | Present exactly `[0f,144f)`, even if the film is entirely empty. |
| Shorten a fixed timeline and later extend it | Preserve placements and keys beyond the end on disk. Show the boundary in the editor. Restoring the end reveals the same material. A temporary export work area has separate state. |
| Trim the last clip | An inferred timeline follows the remaining contents. A fixed timeline keeps its end. Removing the duration declaration restores automatic length. |
| Lift, ripple delete, crop | Lift leaves a hole. Ripple delete closes time in the specified scope. Crop explicitly trims or removes material. A whole-timeline insertion or removal of time also adjusts a fixed duration by the edit delta. |

N4 currently derives length from the last row and requires a nonempty film. A plain head trim changes the parent start and source in-point together. A V1 ripple trim also moves downstream material. Roll changes the shared boundary between adjacent shots. Keep these different intents accessible from both authoring interfaces. [File contract](../../format/spec/project-format.md#rows) · [Editor behavior](../../spec/editor-session.md#history-and-writeback)

Each placement of a nested timeline keeps its own window. Extending a child leaves the parent cut in place. If shortening the child would put a parent use past its available end, report the affected path, placement ID and interval before accepting the edit in the open project. Opening a file on its own can validate only its reachable references. Premiere holds the parent cut fixed and allows black or silence beyond a shortened child. For N4 I propose the stricter diagnostic so a direct author can catch a broken reference before export. [Premiere nested sequences](https://helpx.adobe.com/premiere/desktop/edit-projects/edit-nested-sequences/about-nested-sequences.html) · [NCF finite-source rules](https://github.com/gridaco/nothing/blob/698c0540/ncf/spec/sequences.md#resolving-a-composition-at-time-t)

## 2. One take, a J-cut and a blade cut

The interview sound enters eight frames before its picture. The final second of the film is intentional empty time.

```text
timeline 1 fps 24/1 size 1920x1080
duration 144f
[48f,120f) interview assets/take.mov in 36f -> V1 A1
  A1 [40f,120f)
```

The row range gives the default component window and the parent instant corresponding to the in-point. `V1 A1` routes the picture and soundtrack. The indented range overrides just the audio window. Both components use `source(t) = 36f + (t - 48f)`. At frame 44 the audience hears source time 32f before seeing the interview. At frame 84 both components read source time 72f. Lane occupancy uses each component's actual window, including the eight frames before the default start.

Cut at frame 84 and the two placements read as follows.

```text
[48f,84f) interview assets/take.mov in 36f -> V1 A1
  A1 [40f,84f)
[84f,120f) interview-reply assets/take.mov in 72f -> V1 A1
```

Intersect each component with the time before and from the cut. That preserves the leading eight frames of sound. A cut in an audio-only lead or tail produces only the nonempty component ranges on each side. If the original picture is absent on one side, use a surviving component's range for that row and compute its in-point from the original map. A cut at the outermost edge has no effect. The left half retains its ID. The right gets a fresh ID which redo restores. Both continue to use the original media. GStreamer Editing Services provides an engine precedent for one clip controlling track elements and a split that advances the new clip's in-point. [GESClip](https://gstreamer.freedesktop.org/documentation/gst-editing-services/gesclip.html#ges_clip_split_full)

**Time units.** In this notation `f` means frames at the rate of the declaring timeline, including after `in`. Exact seconds such as `1001/30000s` or `1/48000s` can express source offsets and subframe audio edits. Changing the authored rate preserves frame numbers for frame literals and elapsed time for second literals. Picture gestures snap to the frame grid. Preserve the exact map through nesting. Sample footage by presentation timestamps, evaluate a scene's keys on its own clock, and sample audio on one root output grid. Preserve the offset between streams that have different starting timestamps. [NCF sampling](https://github.com/gridaco/nothing/blob/698c0540/ncf/spec/sequences.md) · [NCF frame and time keys](https://github.com/gridaco/nothing/blob/698c0540/ncf/spec/animation.md) · [FCPXML timing](https://developer.apple.com/documentation/professional-video-applications/timing-attributes)

**Reproduced in today's engine.** At 30000/1001 fps, place a 48 kHz stereo PCM ramp on `[0,2)` with source in-point 1. Compare its mix against `[0,1) in 1` followed by `[1,2) in 2`. Both contain 3,203 stereo sample frames. At output sample 1,602 the intact take reads source sample 3,204 and the split take repeats 3,203. All 1,601 remaining sample frames differ. At 24 fps all 4,000 match. The check used authored files, `Project::load` and `export::write_pcm`. The existing reader rounds parent start and source in-point separately. Compare complete PCM in the regression. Checking output duration alone would pass. [Reader](../../engine/src/project/composition.rs) · [Mixer](../../engine/src/export.rs) · [Existing audio tests](../../engine/tests/export_audio.rs)

## 3. Tracks, source outputs and sync

- **One imported A/V take has one ID and one source map.** The editor displays the occurrence on both lanes. Moving it moves both components. A component trim creates a J- or L-cut and retains sync. Detaching creates a separate placement with the same initial map. Linking a separate recorder's WAV to a camera take needs an explicit relationship between independent placements. Repeated uses of one file remain independent. FCPXML's combined asset clip and Premiere's per-instance links support these distinct editorial needs. [FCPXML asset clip](https://developer.apple.com/documentation/professional-video-applications/asset-clip) · [Premiere linked clips](https://helpx.adobe.com/premiere/desktop/add-audio-effects/basic-audio-editing/link-audio-and-video-clips.html)
- **V and A identify output lanes.** V lanes composite picture in order and A lanes feed the mix. The source stream, its channel layout and its editorial destination are separate choices. A stereo soundtrack can occupy A1 as one component. One picture and one soundtrack can omit stream selectors. Ambiguous multi-stream media requires an explicit selection. An unavailable output should identify the source and placement. Apply the same rule to a movie, scene and nested timeline. A take on V2 needs no artwork wrapper. Its native display geometry and a placement transform determine how it fits the canvas.
- **Ripple has a scope.** A sync relation tells which components travel together. Ripple scope specifies which downstream placements move. The kernel resolves the mode, participating lanes and collisions into one transaction. An excluded music bed crossing the cut stays parked. Removing time from that bed explicitly includes it. A title meant to travel with a shot needs an authored attachment if that behavior is to survive reopening. Today ripple guesses an attachment from the shot beneath the first frame and reorder behaves differently. Premiere's sync locks and Final Cut's connected clips illustrate why an editor's choice of gesture also needs to declare its scope. [Current ripple rules](../../spec/editor-session.md#history-and-writeback) · [Premiere sync locks](https://helpx.adobe.com/uk/premiere/desktop/edit-projects/change-clip-sequence/sync-lock-to-prevent-changes.html) · [Final Cut connected clips](https://support.apple.com/guide/final-cut-pro/connect-clips-ver7a77ef9e/mac)

## 4. What an edit owns

| Intent | File meaning at unit playback speed |
| --- | --- |
| Move | Translate the component windows and the placement-owned animation together. Keep the source in-point. |
| Trim | Reveal or hide time at one edge. Preserve the source map at every surviving instant. A head trim of the default window therefore advances its in-point by the same delta. |
| Slip | Shift the source map inside fixed component windows. Keep placement opacity, gain and mask keys at their times. |
| Roll | Move the shared edge between adjacent placements. Keep the outer bounds, both source maps and the timeline end. |
| Split | Partition the component windows. Preserve picture, PCM and the sampled effect curves. Partition existing placement-local camera cuts and carry the active camera across the blade. |
| Nest / open source | Nest explicitly creates a reusable definition. Open source shows its full timeline with the current use's window indicated. An edit inside that definition reaches every use. |

In NCF, changing just a placement's `begin` leaves its placement keys at their addresses in parent time. A move gesture can change both. A blade between easing keys must preserve the interpolation on each side. Give both halves independent copies of the original per-use curve, including keys outside their windows, so that extending either half reveals the animation. The source artwork and its own keys remain shared. After Effects retains the original keyframes on both split layers. [NCF placement and source clocks](https://github.com/gridaco/nothing/blob/698c0540/ncf/spec/sequences.md#example-and-expected-samples) · [After Effects layer split](https://helpx.adobe.com/after-effects/desktop/work-with-layers/select-and-arrange-layers/selecting-arranging-layers.html)

## 5. Writing the file directly

Use `composition.timeline` for a packed editorial timeline. Require readable placement IDs unique within their declaring file. Address a nested occurrence by the chain of placement IDs. Use explicit relative filenames, including extensions. Picture order comes from lanes and time comes from ranges. Authors can group independent rows by beat or by lane. Validate overlaps on the affected lane and preserve comments, quoting, grouping and unrelated bytes during a local edit.

An agent should be able to inspect a frame by ID and read the parent range, mapped source instant and contributing routes. Identify a component independently of its destination when it can be rerouted. For structural errors, return the file, line, owning ID and conflicting range without starting a renderer. Report media-dependent checks, such as a source overrun or ambiguous stream, separately so an author knows what was actually verified.

A standalone `.nothing` master already owns its sequence timings. N4 edits those placements directly, or explicitly imports the master as a new editorial document. A companion may store editorial organization keyed by identity. One occurrence has one timing owner. Translating selective outputs or fixed duration into standalone NCF needs an agreed representation or a specific conversion diagnostic. NCF currently leaves stream routing and declared scene duration open. [NCF cutover issue](https://github.com/gridaco/nothing/issues/149) · [NCF open questions](https://github.com/gridaco/nothing/blob/698c0540/ncf/spec/sequences.md#open-questions)

Absolute ranges make “what plays at 84?” local to the relevant rows. A long ripple can still require hundreds of coordinated changes. Give CLI and desktop the same typed edit planner. A preview should report affected IDs, lanes, ranges, source offsets, duration and conflicts. Applying it at the reviewed revision must yield the same authored meaning as directly writing the end state. A raw file edit describes a result and can be validated without inferring a gesture. Undoing a person's split should preserve an agent's change to a neighboring row. [Current agent workflows](../../AGENT_READINESS.md) · [History and concurrent edits](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)

## 6. Editorial markers

**Put point and range markers in `.timeline`.** Every timeline definition can own cues, including a timeline opened as a child. The timeline opened as the film supplies the master ruler. Project-wide marker search is an index of owners and uses. A project with two independent cuts has two rulers and no meaningful global frame 96.

### What the author writes

```text
timeline 1 fps 24/1 size 1920x1080
duration 144f

marker act-two at 96f "Act II"
marker mix-pass range [72f,120f) "Review dialogue balance"

[48f,120f) interview assets/take.mov in 36f -> V1 A1
  marker breath at 60f "Breath before the answer"
```

A **ruler marker** belongs to the declaring timeline. It can mark a beat in a gap or span several clips. A **placement marker** belongs to this use and records a coordinate on the source's presentation clock. In the example, `breath` appears at parent frame 72 because the source is already at 36f when the clip starts at 48f. Slipping the in-point to 40f makes it appear at 68f. Another placement of the same MOV has no such note. All `f` literals still use the rate declared by the file that spells them. Exact seconds also work.

Give markers stable, file-unique IDs, a point (`at t`) or positive half-open span (`range [a,b)`), and an optional quoted label. Use nonnegative addresses. A zero-length range is a diagnostic pointing the author to `at`. A true one-frame range stays distinguishable from a point. Overlapping ranges, coincident points and repeated labels are valid. Markers can exist in an empty film, on its end boundary, or outside its current presentation window. Adding one leaves duration, gap occupancy, picture, PCM and the export work area alone. A chapter list can later explicitly select markers for delivery. Names, colors and ordinary review notes should never implicitly publish a chapter.

Nesting applies to timelines and their placements. A point can sit inside several ranges without becoming a child of any of them. Moving a review range moves that annotation alone. Start with these two owners. Add a track-specific owner only with a use case that requires the cue to follow that track. Tags could group cues across ranges or owners without introducing another clock.

A **shared source cue** on a nested timeline is simply a ruler marker in that child file. Every use can show it. Logging a cue on a raw MOV for *all* uses is a third authoring intent. Defer its storage until the project has a defined owner for asset metadata. Per-use annotations already work without modifying the media. A standalone NCF scene likewise needs an explicit editorial metadata owner before shared cues can be written to it.

### What the editor shows

Show the active timeline's cues on its ruler, placement cues on their clips, and projected child cues as a distinct, optionally visible overlay on the containing clip. Entering a child shows its full local ruler. Adding a ruler cue in the active scope writes that scope. A placement cue action targets one named placement. Selecting a projected cue identifies its origin and offers **Open owning timeline** or **Annotate this use**. The latter creates a new cue in the parent. For a child ruler cue, opening and editing its definition changes every occurrence. Keep jumping and snapping to point or range boundaries separate from an explicit blade-at-marker command.

Project through the same exact time map used by the take. For a unit-speed occurrence, `parent = placement start + (source time − source in)`. Clip to the union of its authored component windows and each enclosing presentation window. A J-cut can expose a cue during the sound lead. An A/V overlap shows it once. Preserve distinct visible fragments when the windows are disjoint. Muting a track leaves its editorial cues inspectable. A point at an exclusive out-point stays visible in the owner's index and does not project through that end. Never serialize a projected copy into the parent.

For example, in a 24 fps child, `range [12f,36f)` is `[0.5s,1.5s)`. Place that child twice in a master, first at `[2s,3s) in 1s` and again at `[5s,6s) in 0.25s`. The master shows **[2s,2.5s)** and **[5.25s,6s)**. A point at child frame 24 appears at **2s** and **5.75s**. An inspector or CLI query should return the owner file and marker ID, full local coordinates, occurrence path, and exact visible point or fragments. That lets an agent distinguish “rename this cue everywhere” from “add a note to the second interview.” Rendered ruler labels may round for display.

### What edits do

| Edit | Ruler markers | Placement markers |
| --- | --- | --- |
| Move, trim, roll or slip a clip | Stay at their authored ruler positions. | Follow the marked source instant. A trim hides or reveals a cue. Preserve its full authored coordinates. |
| Blade a placement | Stay on the ruler. Child cues project live through the new uses. | Partition annotations on the source clock at the blade, including hidden handles. A point exactly there goes right. Transfer an intact cue with its ID. A crossing span becomes two independent spans, left retaining the ID and right taking a new one. Undo restores the original span and ID. |
| Duplicate, detach or delete a placement | Stay on the ruler. | Duplicate copies with fresh IDs. On component detach, the original placement keeps its annotations. Deleting the placement deletes its own cues. |
| Nest selected placements | Parent ruler cues stay in the parent, including those inside the nested time range. | Annotations accompany the moved placements into the child. Preserve their source instants under any clock conversion. |
| Shorten a fixed timeline | Keep the full annotations available for a later extension. | Keep the annotations on their placements. |
| Ripple selected lanes | Keep sequence cues fixed by default. | Follow their placements. The planner reports the affected occurrences. |
| Insert or remove time across the sequence | Apply the time edit to ruler cues in the same undo step. | Follow the edits to the owning placements once. |

For a sequence insertion at `p`, a point or range starting at `p` moves after the inserted time. A range ending at `p` keeps its end. A range strictly straddling `p` grows. For removal of `[a,b)`, remove points inside and shift a point at `b` to `a`. Retain the surviving portions of a range, closing the removed time between them. Delete a fully covered span. Preview marker moves, deletions and splits alongside the clip changes. Direct file edits change only the fields the author writes.

### Precedents and qualification

- OTIO attaches a marked range to an item's own clock, including clips, tracks, stacks and gaps. Its zero-duration form represents a point. The top-level tracks stack is the natural counterpart for our ruler. For a clip routed to multiple OTIO tracks, an adapter needs to retain occurrence identity across components. Report unsupported owners or preserve their meaning explicitly, especially for an annotated OTIO gap. [OTIO time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html#markers) · [OTIO schema](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-serialized-schema.html)
- After Effects distinguishes composition and layer markers and supports both points and durations. Nesting creates copies that need an explicit refresh. Live projection avoids stale child cues while leaving the parent a place for its own notes. Premiere exposes sequence-marker behavior as a ripple option. That supports making scope explicit in N4's edit planner. [After Effects markers](https://helpx.adobe.com/after-effects/desktop/work-with-layers/work-with-layer-and-composition-markers/layer-markers-composition-markers.html) · [Premiere ripple edits](https://helpx.adobe.com/uk/premiere/desktop/edit-projects/trim-clips/perform-ripple-edits.html)
- Kdenlive distinguishes shared bin-clip markers from timeline cues. Apple's FCPXML encodes an editorial point marker with a one-frame duration and uses separate keywords for ranges. On interchange, distinguish a point from a genuine one-frame annotation and report a range that cannot be faithfully represented. [Kdenlive markers](https://docs.kdenlive.org/en/user_interface/menu/markers_menu.html) · [Apple's marker and keyword examples](https://developer.apple.com/documentation/professional-video-applications/associating-ratings-keywords-markers-and-metadata-with-media)

Before cutover, use the two-use example above with a mixed-rate parent and a second nesting level. Exercise an exact blade-edge point, a crossing range, the same marker ID in two different files, a silent gap, an audio-only lead, a ruler cue past the fixed end and both ripple scopes. Compare direct file authoring with headless edit, undo and reopen. A marker-only change should refresh the timeline and marker index while reusing cached frames and the prepared mix.

## Decision order and release evidence

1. **Time, gaps and extent.** Exercise an empty timeline, a blank tail, a muted last clip, reversible shortening, a nested use past the new end and an upper-track hole revealing a lower track. Make the fractional-rate PCM check a regression before shipping the blade tool.
2. **One placement and its routes.** Use the interview above and a movie with different stream start times. Compare direct seek, playback, nesting and range export on both sides of a split. Cut through an eased curve, a camera change and an audio-only lead. Exercise detachment, a separate recorder and a nested source with sound on V2. Settle stream selector, sync-link and attachment syntax using those films.
3. **Independent authoring.** Have a fresh agent use only a candidate guide to split the second use of a take, preserve a J-cut, close a gap with a continuous music bed, and leave a fixed blank tail. Compare the reopened result with the Rust/CLI intents. Record wrong reads, corrections, incidental diff size, picture/PCM parity and selection across undo. Try the same tasks against a duration-ordered cut list before freezing the grammar. In one initial text-only trial an agent correctly derived the J-cut split above and flagged the unspecified appearance of empty picture. It had been given the mapping formula. Comparative trials and an executable grammar are still needed.
4. **Cutover.** Put accepted syntax, reference reader/writer and conformance fixtures in `format/`. Put edit policy and reversible operations in the kernel. Update the CLI, Python, Electron, examples and agent guide together. Convert checked-in films and compare picture and sound, recording intentional changes. Preserve the independent semantics of old rows whose linkage is unknown. Keep a historical input and a one-way development converter. Ship a single reader for the new format.

Transitions with source handles, speed changes and channel remapping need separate fixtures. The split proof here covers unit speed. [Editor backlog](../todos/editor.md#e5--delete-duplicate-copy-and-add--delete-is-built)
