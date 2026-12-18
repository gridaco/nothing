# Ring 1 · What a tool can rely on

**Capability review · 15 December 2026 · [M9 access audit](sdk-harness/completeness.md) on 17 December.**
**[M11 · 18 December](sdk-harness/foundation.md).** Retain P01–P12.
Record three independently observable operations already in use as
[P13](#p13), [P14](#p14) and [P15](#p15). None requires a new SDK
export. See [each heading](archetype-index.md) for the smallest route.

Start with the smallest operation
that preserves information or supplies an authoritative answer. For example,
a tool can invert a supplied time mapping with arithmetic. A complete
answer depends on the reader resolving every use in the current cut.

These IDs identify contracts for review. They imply no new API, class,
package or release. The [owning specifications](../spec/README.md) decide
behavior. Compare the [Ring 0 decisions](ring-0.md) with the
[foundation study](archetype-study.md) and [ledger cases](archetype-index.md).

## Access today

Python means the [local `import nothing` trial](../../sdk/python/README.md).
A dash means no direct operation on that surface. A Python program
can separately invoke the [CLI](../cli/README.md). A format rule can outstrip
the native profile. Reading a value confers no permission to change the film.
For the current writer, see the [NCF authoring audit](../../sdk/python/parity/README.md).
It distinguishes fields, animation targets and morph targets on each owner.
The separate [saved editor](../../sdk/python/README.md) shares the distribution.
P12 below concerns revising a received file through `nothing`.

| Operation | Python | Saved meaning | Native access | Host authority |
| --- | --- | --- | --- | --- |
| [P01](#p01) Build a drawing | `Scene`, groups, [geometry and paint](sdk-harness/graphics.md), meshes, [rigs](sdk-harness/rigging.md), styled text, spans and 2D cameras | NCF artwork and views | NCF reader | — |
| [P02](#p02) Author a track | [Frame and second keys, easing, repeats, actions and plays](sdk-harness/timing-composition.md) on the supported properties | NCF keys | Scalar track edits and camera selection | Edit shared artwork |
| [P03](#p03) Attach a drawable | Shapes, groups and sequences on bounds, contours or vertices | NCF locators | Resolve during painting | Edit owning scene |
| [P04](#p04) Freeze a drawing | `freeze`, `ncf` | NCF bytes | Read the document | — |
| [P05](#p05) Request local samples | `Source.request` | — | — | — |
| [P06](#p06) Map a placement | `Timeline.place`, `Composition.place` and `sequence` share `source_time` | NCF sequences, timeline rows and markers | Sequence resolver, row reader and writer | Edit owning scene or index |
| [P07](#p07) Inspect occurrences | [`nothing.delivery.inspect`](sdk-harness/delivery.md) | — | `n4 inspect` | Read session snapshot |
| [P08](#p08) Sample a property | — | NCF evaluation | Rust sampler | Read supported properties |
| [P09](#p09) Render a picture | `render` via CLI | — | Rust requests, CLI batches | Select revision and display |
| [P10](#p10) Composite a drawable | [Blends and filters](sdk-harness/graphics.md), local masks, mesh clips, [masked stacks and shared matte sources](../../sdk/python/README.md#mask-a-stack-of-shots-experimental) | NCF paint and scope | Native renderer | Select supported profile |
| [P11](#p11) Mix sound | Place audio rows and author sequence gain | Timeline and NCF clocks | Rust PCM export, static NCF gain | Monitor or deliver |
| [P12](#p12) Revise a document | — | Source-preserving edits | Patch and check | Accept an edit and save |
| [P13](#p13) Read local declarations | `edit.controls` for a frozen drawing or file | Named inputs, actions, cameras and authored cues in their respective formats | Format readers, including `read_markers` | Choose the document revision |
| [P14](#p14) Measure one line | `typography.measure` for advance and placement | Text and project font references | `measure-text` including cluster starts | Select entry and available fonts |
| [P15](#p15) Read a solved local turn | — | Constraints and inputs, no saved answer required | Native motion sampler, private placement probe | Choose capture, occurrence and inputs |

## P01

**Build a drawing.** A script owns a fresh canvas with an optional rate.
Supply two positive finite dimensions in scene units or omit both to
inherit the enclosing viewport. [Standalone rendering](sdk-harness/release-profile.md#what-escaped-the-count)
requires known dimensions. Adding finite geometry and paint changes
that draft. A rectangle returns a handle to that invocation. Two calls with
identical inputs create distinct shapes. An invalid addition leaves earlier
work intact. A Boolean needs two operands before a freeze can succeed.
Discarding a private draft can abort a larger construction.
For a borrowed parent, a successful insertion stays in the draft if
the next call fails. [The meter comparison](sdk-harness/foundation.md#what-a-borrowed-handle-knows)
requires the target's actual optional rate before appending a new timed
child. A caller may retain this fact for handles it owns. A bare handle
does not currently expose it.
The [M12A trial decision](sdk-harness/authoring-handles.md#smallest-clock-read)
limits the proposed rate read to groups. It supplies no time origin or
proof that an unrelated operation can succeed.
In the [M12C route](sdk-harness/discovery-inputs.md#when-a-list-is-also-an-iterator)
a list reported three vertices but supplied two. Use the same captured
values for count checks and encoding. Refuse iterator inputs to batch
edits before reading them. Preserve the attached vertex on failure.
Handles survive a freeze and have no identity in a reopened file.
Named groups serve as bones, goals and pose parts. A group can
declare a [morph](../../sdk/python/README.md#turn-and-blink-independently-experimental)
and expose it as a bounded parameter. Keep the target on the affected
property. Skin weights belong to the contour or mesh. The reader
solves IK, spring motion, corrective weights and pose visibility.

[Python construction](../../sdk/python/README.md#move-a-group-and-keep-the-caption-fixed)
includes nested local coordinates and [editable NCF text](../../ncf/spec/text.md#content-and-ownership).
Spans nest and append literal copy. N4 resolves glyphs, line breaks
and layout. [Measure one line](../../sdk/python/README.md#move-the-letters-experimental)
through the matching N4 CLI. [Entry-bound measurement](sdk-harness/inspection.md#will-the-label-fit)
uses the chosen project's fonts. The Python result exposes advance and
can place pieces. Raw cluster starts remain a native observation.
The [editor geometry trial](sdk-harness/five-edits.md#text-measurement)
read an isolated line’s layout through the existing host. Visible ink,
layout and identification of a resolved font are distinct observations.

## P02

**Author a property track.** On a timed drawing, two or more strictly
increasing keys define a track. Keep integer frames or exact seconds
on each key. Continuous properties support hold, linear and spline
intervals. Discrete ones use hold. The [graphics
trial](sdk-harness/graphics.md) covers registration, dimensions, paths,
paint layers, brush settings and filters on their own elements.
Drawable transforms affect the assembled picture. The [contour trial](sdk-harness/film-animation.md#paths-and-strokes)
adds stroke trim, width, color and an attached group's `along`. Replace an existing
key through its handle. Require explicit overlap for a second contribution.
Reject ambiguous edits and missing addresses. A repeated interval
starts over at interior boundaries. At its final boundary the default
`remove` reveals the current underlying value and `freeze` holds the
last value. Scheduled plays can fade against that underlying motion.
In the [text trial](sdk-harness/film-animation.md#text-choreography),
copy takes hold keys on a leaf text or span. With no local base,
releasing a span's size restores its parent's current size. The
reader shapes and positions the sampled copy.
[NCF key addresses](../../ncf/spec/animation.md#key-addresses) also admit
seconds. Preserve that choice on edit. At 30 fps, frame 12 and ½ s differ.
The [native scalar editor](../format/src/ncf/animation.rs) can revise saved
tracks. Resolving two keys to one instant requires a diagnostic.
In [dev21](sdk-harness/authoring-playback.md#fix-the-answer-at-the-point-of-use)
an unsupported key container raises `TypeError` and a one-key list
raises `ValueError`. The [M12C comparison](sdk-harness/discovery-inputs.md#which-hint-survives-a-second-caller)
keeps the broader hints to preserve prebound lists. Require the
accepted runtime containers in local help.
The [M12A receiver contract](sdk-harness/authoring-handles.md#receiver-contract)
separates creating tracks from revising them. Dev21 still lets a bare
property reach one action track and a returned track create a new one
on a different clock. Carry the stricter rules into M13.
The [Last train revision](sdk-harness/library-helpers.md#a-replacement-hold-can-hide-the-flash)
required the first track even after a second started on the same
frame. Retaining the child alone did not preserve that selection.
Adding a third track changed the winner.
Keys on a morph's weight time the performance. A target at weight
one or an in-between describes a shape. Revising it leaves that timing
alone. A track and a morph cannot both write the same property.

The [camera trial](sdk-harness/film-animation.md#camera-and-framing)
adds center coordinates, zoom and roll to the scalar properties. The
scene owns a separate held track selecting a named view. Its first
key selects the initial camera at frame zero. A cut selects a different
view at the current scene time. It has no in-point or source clock to
map through [P06](#p06). A caption placed on another track has its
own clock and view.

## P03

**Locate an attachment.** The scene stores a dependent, its geometry host,
one locator and any local offset. At each sample the evaluator resolves
the point and optional orientation before applying the dependent's own
transform. A bounds fraction follows a width edit. A stamped point stays
fixed. [Contour locators](../../ncf/spec/attached-drawables.md#locators)
support `along` and `vertex` with distinct corner directions. An ambiguous
multi-contour host cannot supply either. A strict reader refuses that
sample. The attachment survives reopening without the generating script.
Use [`attached`](../../sdk/python/README.md#fit-a-title-to-a-ticket-experimental)
on a geometry host. Revise the locator on the dependent with `locate`.
An intervening group or inline sequence retains the host. Editing the
geometry moves the attachment with it.
The [dock retake](sdk-harness/measurement.md#back-to-the-dock) kept
per-vertex cues after a reroute. An unchanged distance fraction could
miss that same vertex. Trim follows local distance, even under a
nonuniform transform. The author chooses which relationship to preserve.
Check validity on the sampled contour. A vertex can be absent
[one frame before the cut](sdk-harness/authoring-playback.md#recover-one-bad-frame).
A mesh pin repaired from approved correspondence still has separate
[rebind conditions](rfcs/0015-mesh-point-attachment.md#when-to-resume).

## P04

**Freeze a drawing.** A [working scene](../../sdk/python/src/nothing/_scene.py)
produces an immutable `Drawing` with owned UTF-8 NCF bytes. Later edits
leave it intact. The caller chooses whether and where to save it. Capture
retains tracks, so a drawing alone cannot certify a still. Construction
can also exceed [native rendering limits](../../sdk/python/RENDER.md).
Rendering can fail after a successful freeze.
The snapshot owns its reference text. It does not retain the bytes at
that path. A child gaining sound can change its parent's admissibility
without any change to the [parent bytes](sdk-harness/authoring-playback.md#adding-sound-can-invalidate-the-parent).

## P05

**Request local samples.** The producer supplies a positive exact duration
in seconds, a positive exact rate and a callback. Validate a nonempty
ordered sequence of integer frames before making any calls. A frame exists
when `0 ≤ i / rate < duration`. Invoke once per entry, including repeats,
with local seconds as a `Fraction`. Return results unchanged in a tuple. A
callback exception stops the batch and earlier effects survive. The
producer controls state and reproducibility. Repeating an address gives
no right to skip a call. [Source tests](../../sdk/python/tests/test_source.py)

For a producer that permits reuse, separate the identity of requested
work, the digest of delivered files and the decoded pictures. A moving
edit can reuse a prepared take. The [sail comparison](sdk-harness/producer-handoff.md#what-ran-again)
also found identical pictures in files with different metadata. P05
does not make a callable an input that a native project can reopen.
The [interrupted handoff](sdk-harness/delivery-review.md#retry-a-producer)
staged seven pictures before the supplier failed. Continuing with a
different take produced a valid but mixed delivery. The producer
must know when an earlier result still belongs to the requested work.

## P06

**Map a placement.** A [timeline row](../../timeline/spec/README.md#in-point)
selects a target on one track over `[start,end)` in film frames. For
an active parent frame `f`, local seconds equal
`(f − start + in) / parent_rate`, with `in` defaulting to zero. A disabled
or inactive row contributes nothing to the mix or picture. Reject empty
intervals and overlaps on the same track. A nested timeline has the
same rate and size and must cover its entire requested window. All rows,
including disabled tracks, count toward duration. An [NCF sequence](../../ncf/spec/sequences.md#resolving-a-composition-at-time-t)
maps time inside the scene separately.

The [Python picture trial](sdk-harness/film-animation.md#transitions-and-shot-composition)
maps each active parent frame to source frame `f − start + source_start`
at one rate. Sequence placements can overlap in paint order. A centered
dissolve extends two such intervals and adds an opacity track.
The [project trial](sdk-harness/project-time.md) authors timeline
rows, switches and markers separately. All three kinds of placement
return exact seconds from `source_time` for a parent address inside
their window. This is a clock calculation. Visibility, actual media
coverage and the complete set of occurrences still require the reader.
For inline content and external files, [`sequence`](../../sdk/python/README.md#slip-a-picture-inside-a-fixed-reveal-experimental)
exposes a source in-point in seconds. A slip moves the content while the
placement's mask, gain and motion continue to use the parent clock.
For a referenced drawing, [saved performance inputs](../../sdk/python/README.md#direct-two-copies-of-one-drawing-experimental)
assign parameter values or delay all plays of one action on the
source clock. Other placements keep their own inputs.
The [M9 trim control](sdk-harness/completeness.md#what-does-trim-keep)
shows that agreement on the time mapping leaves editing behavior open.
At 24 fps, trimming the head to 6 can retain sample 18 there or
move the old head 12 there. [Specify the preserved quantity](sdk-harness/editorial-timing.md#predict-the-head-trim)
before choosing a verb. Keep an exact time, a media presentation interval
and a producer's promised coverage separate. A drawing may legally turn
transparent before a requested window ends.

The [M12B contract](sdk-harness/placement-time.md#one-use-at-a-time)
preserves the mapping at retained parent times on a crop. A move
preserves the source selection. A slip preserves the parent interval.
Replacing all three fields together can grow the selection. Apply
these edits to the authored window. A [centered dissolve](sdk-harness/placement-time.md#both-sides-of-a-cut)
extends sampling on both sides and must be removed before changing the
cut. Keep exact units through a [fractional crop](sdk-harness/placement-time.md#the-half-frame).
These are writer decisions for M13 under P06.

The [index writer](../format/src/index.rs) can express a row and the
[marker writer](../format/src/index/markers.rs) a point or range with
a file-unique ID. A ruler point stays on its owning clock. A clip cue keeps
source time. Intersect with the visible source window before projecting
back. Trimming the cue away preserves the authored cue.
Issue known chapters after the last move. Revising an existing
ruler marker belongs to [P12](#p12). A clip point can disappear from a
projection without disappearing from [P13](#p13).

## P07

**Inspect occurrences.** Given a readable project, the native resolver
returns definitions and an occurrence tree. Paths identify individual
uses within that inspection. A host revision is scoped to its session.
The [resolver](../engine/src/project/composition.rs) clips child rows to
ancestor windows, sets their film intervals and advances the in-point for
any clipped head. Apply P06 once using `project` and the adjusted `in`.
The shared definition can include rows absent from this use.

[`Inspection::uses`](../engine/src/inspect.rs) finds structural matches.
In [Mist Cuts](../examples/mist-cuts/composition.timeline) five paths place
`motion.nothing`. Four request its frame 36. In the second use of Inserts,
the drawing starts at local frame 48.
[Projected markers](../spec/editor-session.md#marker-views-and-edits)
retain exact rational bounds. A trimmed direct cue can be hidden while a
projected child cue can be absent. Missing media may prevent inspection.
A failed open gives no evidence of zero uses.

The [delivery trial](sdk-harness/delivery.md) reuses this projection.
An optional N4 check also reports the files the loader consulted. A
single movie input can serve two placements. A brush can serve both
without having an editorial placement. The file list and occurrence
tree answer different questions.

For an [exhaustive structural search](sdk-harness/foundation.md#what-is-complete)
require the entry, capture, domain of definitions, film grid, path,
definition key, track, enabled state, clipped project window and adjusted
head. The native catalog describes the opened entry. A producer can
supply a larger roster. The Python view lacks a complete catalog and a
revision token. Preserve unavailable, unknown and known with zero hits.
A dependency in a nested NCF drawing can have no timeline row.
Read one document's own declarations through [P13](#p13).
In [two clipped edits](sdk-harness/delivery-review.md#zero-occurrences)
the same paths and occurrences hid a change to the catalog. Trial
the exact definition IDs from the same checked response in M13.
Rechecking [a transferred folder](sdk-harness/delivery-review.md#a-second-operator)
also needs the sender's record of entries and bytes. A successful
inspection alone cannot identify that revision.

## P08

**Sample an authored property.** For a document, owner, property and
exact local time, the [NCF sampler](../format/src/ncf/sample.rs) applies
the owner's rate, interpolation, repeat and release rules. The value
belongs to that sample. The [editor](../spec/editor-session.md#reading-and-setting-a-value)
can map a placed frame to supported fields and distinguish written,
default, keyed and held states. A held inspector field can be unavailable,
even when the renderer can draw it. Preserve off-grid keys. A sampled
rotation alone cannot answer a question about a simulated joint.

In [M10C](sdk-harness/native-evaluation.md#which-angle), one bob had
−30° written locally, −27.709885° locally after the spring and
+2.290115° in the world. Preserve the requested stage, space and
occurrence. The [motion evaluator](../../ncf/shared/motion/README.md#reuse-during-sampling)
shared prior steps for identical inputs. Use [P15](#p15) for the
post-spring observation. A correct reading here can disagree with it.

## P09

**Render a picture.** The [Python adapter](../../sdk/python/RENDER.md) sends
one frozen drawing and ordered frame indices to a strict CLI batch.
Success yields owned PNG bytes for each entry, repeats included. A failed
batch yields no tuple. A still has frame zero. The operation cannot sample
a collection of different drawings in that call.

The [native evaluator](../spec/render-requests.md#sources-and-samples)
accepts a source snapshot, frame or exact seconds, and output size.
Fractional-frame samples with authored exposure are unsupported. Refusal
precedes admission. Each admitted request settles once with a picture,
failure or cancellation tied to its request and snapshot. Returned pixels
survive later requests. An uncached movie sample can fail after replacement.
[Latest-only cancellation](../spec/render-requests.md#admission-and-completion)
controls a stream. A [metadata edit](../spec/host-protocol.md#live-project-reload)
can leave an in-flight picture valid across revisions.
Neither a successful open nor two good neighbours certify the frame
between them. Record the painter as well as the reader. A
[nine-stop ramp](sdk-harness/authoring-playback.md#the-nine-stop-ramp)
rendered with the CPU painter and crashed a GPU process. A crash
violates the expected outcome and remains [open for N4](todos/ncf.md#work-after-the-authoring-cutover).

## P10

**Composite a drawable.** At one sample the renderer combines the owner's
content, its [mask](../../ncf/spec/graphics.md#mask-on-a-shape) and the
earlier painting in the specified scope. A backdrop blur sees earlier
neighbors. A source blur sees the owner's isolated input. Apply mask
coverage and opacity once. Preserve [encoded sRGB blending](../../ncf/spec/spatial.md#compositing-and-coverage)
and [premultiplied linear sRGB Gaussian filtering](../../ncf/spec/filters.md#operations).
Opaque black reveals through an alpha mask and hides through a luminance
mask. Neither exposes an arbitrary sibling as a reusable texture.
A [backdrop blur](../../ncf/spec/filters.md#backdrop-blur) on a group or
sequence requires an explicit mask. Missing it requires a diagnostic.
Use one local mask source on a shape, group or sequence. A
[clip](../../sdk/python/README.md#clip-by-a-painting-experimental) instead
references named painted meshes on the same timeline.
Moving a blur into an isolated group can remove its entire input.
Keep the compositing boundary explicit. [Half-transparent white on black](sdk-harness/authoring-playback.md#two-picture-differences-from-m10e)
yielded 128 in one NCF drawing and 188 between linear-light timeline
tracks. A reference for one path need not be a reference for the other.

To [join the rims of moving panes](sdk-harness/foundation.md#when-two-windows-touch)
combine geometry with P01 and animate its operands with P02. Paint the
result once. The N4 painter stroked the boundary and softened the stripe.
The standalone previewer refused the derived stroke.

## P11

**Mix sound.** [NCF](../../ncf/spec/sequences.md#audio-sampling-and-mixing)
includes samples in an exact interval `[a,b)` at rate `R` using
`[ceil(aR),ceil(bR))`. Apply parent gain once to the child sum. Two
0.75 inputs under gain 0.5 yield 0.75. [N4's NCF audio reader](../engine/src/project/ncf_audio.rs)
requires aligned stereo 48 kHz PCM WAV and static gain for these references.
It refuses unsupported phase or gain. The Python writer can record a
gain track for another reader. It neither loads nor mixes the samples.
The restriction follows the intersecting audio window through its
ancestors. An equal-valued track, a silent file or zero gain above the
track can still fail at open. Verify [sample frames](sdk-harness/authoring-playback.md#adding-sound-can-invalidate-the-parent)
independently of picture output.

For timeline rows, [N4](../engine/src/export.rs) rounds absolute film
boundaries to the nearest sample before subtraction. At 30000/1001 fps
the first boundaries are 0, 1602, 3203. `write_pcm` delivers a stereo
float file with the final sum clamped to [−1,1]. The file outlives the
job. The [device meter](../spec/host-protocol.md#master-audio-meter)
clears its sample peaks on read. Neither a stem nor integrated loudness
can be recovered from those peaks.

## P12

**Revise a document.** Given source bytes, an authored address and a
supported change, [`patch-detail`](../cli/README.md) returns revised
source preserving the rest. Checking a candidate leaves publication with
the writer. An [editor command](../spec/editor-session.md#addressing-and-state)
uses a session revision and target. Stale requests fail. Accepted edits
advance the revision. A shared definition edit reaches its other uses.
[Save policy](../spec/editor-session.md#writing-as-it-goes-beside-another-writer)
determines persistence and conflict handling. A manual-save draft can
survive a disk conflict. An occurrence address can expire on a move.

The [rig editing trial](sdk-harness/rig-trial.md) asks which of these
obligations three tools share. A valid revision can preserve every sampled
picture while losing the evidence needed for a later repair.

The existing [marker command](../spec/editor-session.md#marker-views-and-edits)
checks the file, ID and session revision. Two accepted marker changes
can have two undo steps. Editing a single direct reference requires
the owning revision and row. Promising to change only one occurrence
also requires checking other readers and any shared ancestors. A
[staged copy](sdk-harness/received-artwork.md#isolate-the-return)
has no authority to commit a set of files atomically.

## P13

**Read local declarations.** Given one document revision and a kind,
return its declared members with their owner and authored units.
Distinguish an absent member from an unreadable input. An action and a
parameter can share a name. A bounded computed output is ineligible.
[Drawing controls](sdk-harness/inspection.md#what-can-this-bird-do)
assume valid source and exclude linked controls. The caller keeps the
revision alongside the result. The operation needs no placement or time.

The [camera and marker comparison](sdk-harness/foundation.md#what-is-declared)
checks the same distinction outside performance inputs. A dormant camera
can be read from the frozen NCF. [Timeline markers](../format/src/index/markers.rs)
retain the authored owner and frame or seconds address even if the
projected cue is absent. These views have different schemas. No common
object tree, Python marker reader or camera enumeration API is implied.

## P14

**Measure one line.** Given the copy, supported style and optional
entry binding, let the native text engine resolve the face and shape
the line. Return local advance and safe placement information or
report the unsupported layout. [The label trial](sdk-harness/inspection.md#will-the-label-fit)
crossed a 296-unit limit by changing the binding alone. Trailing space
added 7.392 units while the ink stayed fixed. Preserve the selected
entry and remeasure after copy or binding changes. The installed helper
can position pieces. Raw cluster starts are a native answer. Arbitrary
substring splitting and general paragraph layout remain outside this operation.
In the [same-width replacement](sdk-harness/measurement.md#what-width-misses),
changing just the bound bytes preserved the advance while moving both
word pivots. Remeasure after a face change, including one at the same
path. A line snapshot cannot carry a project's fonts into standalone
rendering. Review the saved drawing in its intended entry.

## P15

**Read a solved local turn.** On a specified capture and occurrence,
map the film address through [P06](#p06) and supply effective performance
inputs and required history. The evaluator returns the selected joint's
parent-relative rotation in clockwise degrees after the spring, or a
failure identifying the unavailable reading. Keep time, stage, space
and occurrence with each answer, including duplicates. A hidden joint
can have a measurable angle. A visible one can have a different world angle.

The [private two-row probe](sdk-harness/native-evaluation.md#which-angle)
supplies placement context around the existing native sampler. A
[second comparison](sdk-harness/foundation.md#which-answer-can-be-reused)
holds source time fixed and changes the saved performance. Do not share
prepared history across those inputs. This narrow reading supplies
neither a general pose query nor a Python binding.

## What the tools actually need

These [five trials](sdk-harness/contracts-01.md) and sixteen comparisons
exercise the contracts. The middle column names the minimum input or
operation. The final column marks where a stronger promise changes owner.

| Tool | Sufficient for the narrow job | Further obligation |
| --- | --- | --- |
| D01 Cut list and chapters | Lengths, roles and P06 rules | Writer validates the complete index |
| D09 Find uses | P07 report and inverse of P06 | Refresh after a slip. Visibility requires evaluation |
| D10 Bake a drawing sequence | P05 and producer-supplied P04 stills | Producer stages and retains accepted files |
| D11 Stagger | Ordered names, spacing and deadline | P02 for authored keys |
| D02 On twos | P05 with paired local indices | Producer supplies repeatable poses |
| Slip edit | Change P06 in-point, check coverage | P12 to change accepted work |
| Clip marker projection | P06 window or P07 projection | Preserve the cue at its owner |
| Retime with a protected hold | Remap supplied key times | P02 must preserve distinct required keys |
| Freeze frame | Constant address into P05 | Retain one result if the producer varies |
| Loop | Modular index on a finite interval | P05 for a procedural source |
| Numbered sequence preflight | Expected versus supplied keys | Producer verifies bytes, timing and coverage |
| Plate adapter | P05 over an identified take | Producer resolves file numbers and presentation intervals |
| Instance overrides | Supplied role table and edits | Persistent correspondence when roles disappear |
| Make independent | Copy a definition and retarget a P06 row | Writer checks references and conflicts under P12 |
| Draw-on with a following tip | [Trim](../../ncf/spec/contour-trim.md) and P03 on the same contour | Author both tracks through P02 |
| Pose grid interpolation | Supplied axes, targets and weights | Received artwork may lack correspondence |
| Mesh pin | Supplied triangle and barycentric weights | Artist resolves ambiguous remapping |
| Text entrance cues | Named times and P02 rules | [Station](../../sdk/python/experiments/station/README.md) uses span color and a shared group exit. Layout stays with the reader. |
| Caption pagination | Group supplied words with original times | [Text layout](../../ncf/spec/text.md#layout-at-a-sample) for measured wrapping |
| Track matte | P10 for an owned mask | Arbitrary track reads need a defined input scope |
| Batch delivery selection | Unique recipient IDs and a manifest | Producer renders, retries and publishes |

## Where composition fails

**Access first.** Exposing existing text, contour, inspection or PCM
operations to Python changes access. A keyed manifest can also check
the [view quilt](sdk-harness/reserve.md#h02) using time and view together.
It needs no SDK-wide identity scheme. [Optical focus](../../ncf/spec/perspective-camera-optics.md)
already has a scoped trial. A uniform blur cannot stand in for a depth test.

**Open requests to the owners.** These are proposals outside the available
set. Each needs a case its smaller control cannot answer.

| Failure of the control | Smallest additional contract to investigate |
| --- | --- |
| [A missing rig part](sdk-harness/evidence.md#what-disappears-with-the-last-target) leaves no targets to inspect | Author supplies expected roles and correspondence with the revision. Return unmatched roles explicitly. Try a companion record first. |
| The [local angle](#p15) cannot locate a contact point on a deformed mesh | Evaluator would need the requested geometry, stage, space, occurrence and time on one capture. Check against the painted contact after changing the parent transform. |
| A tile misses nearby bloom or display persistence crosses a cut. [Native footage history](../engine/src/plan.rs) stops at that cut | [Renderer](rfcs/0016-programmable-rendering.md#what-the-host-and-author-exchange) declares spatial and temporal reads, extent, edge behavior and reset rule per profile. Refuse unsupported inputs. |
| The final mix cannot recover a muted bus | Mixer names routing and capture points for synchronized stems. External measurement of supplied PCM needs no new mixer primitive. |
| A late success races a newer approval | [Producer and host](rfcs/0015-scripted-sources.md#refresh-without-losing-the-cut) retain identified contents while in use and check the expected predecessor before selecting a complete candidate. A stale result leaves the selection intact. |

Revisit an ID when a second subject exposes a lost distinction. Record
the failing observation and its owner before widening any contract.
