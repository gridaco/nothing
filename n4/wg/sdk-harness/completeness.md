# What can a libnothing author actually do?

**M9 · Completeness audit · 17 December 2026 · Private 0.9.9.dev20**
· [Milestones](milestones.md#next-decisions) · [Next comparisons](../todos/sdk.md)
· [Installed guide](../../../sdk/python/README.md)

**Continue experiments. Hold public support decisions.** An author can build
editable drawings, assemble and revise a film, direct linked artwork and
deliver checked files. The largest gap in the original brief lies between
a Python function answering a request and a film keeping an outside shot
current. The author still has to stage that shot, decide when to regenerate
it and retain the accepted result.

Start M10 with [one shorter shot](../todos/sdk.md#one-shorter-shot). It
tests how an edit maps time across independent clocks.
Then test [what a replacement must preserve](../todos/sdk.md#a-replacement-from-outside-the-film)
using the same distinction between a placement and its source.

## What was counted

These are the M9 counts. The [M10A comparison](editorial-timing.md)
subsequently demonstrated chapter regeneration, selective ripple and
the protected hold. [M10B](producer-handoff.md) demonstrated sequence
preflight on an outside take. [M10C](native-evaluation.md) extended
the swing to simultaneous trims without adding a job.
[M10D](library-composition.md#what-survives-a-refusal) compared
rejected additions on owned and borrowed handles.
[M10E](received-artwork.md) tested saved relationships, one-use edits,
overlapping plays and recovery after a second artist's change.
[M10F](authoring-playback.md) traced saved edits through open and
sampling in two readers. [M11](foundation.md) revisited all 110 headings
and demonstrated coalescence in N4. See the [current register](domain-ledger.md#register).

| Review | Result | What it establishes |
| --- | --- | --- |
| [Job register](domain-ledger.md#register) | 65 terms. 47 shown, 14 partial, 4 with no demonstration. | Evidence under the linked conditions. A local calculation, external tool or experimental reader can demonstrate a job. |
| [Decisions](domain-ledger.md#decisions-by-id) | 22 Trial, 7 Investigate, 19 Local, 2 Redirect, 0 Adopt, 0 Retire. | 50 distinct decisions cover 51 rows because D01 covers two. Fourteen other rows have no decision ID. No domain support commitment follows. |
| [Combined inventory](inventory.md) | 53 production headings plus 65 SDK headings, eight shared, 110 distinct. | A vocabulary for testing the design. The 45 production-only headings include existing operations and work outside the SDK. |
| [Foundation cases](../archetype-index.md) | All 110 assigned a distinguishing edit. 104 remain after removing the original six headings. | The earlier index had 99. Eleven additions and the more specific push-in and inset edits fit the existing thirteen comparison groups. [M11](foundation.md#what-breaks-if-a-rule-is-removed) retained the nine invariants. |
| [NCF profile](release-profile.md#scope) | 747 Level 1 and 26 approved Level 2 brush observations. 44 trial rows excluded. | Documented calls emit these structures. Automatic output counts. A writer can still omit a valid choice, combination or revision. |
| [Paired authoring](authoring-review.md#decisions-by-case) | 18 internal regression requirements plus the saved parameter precision case. | Private TypeScript spike against dev19 and a corrected reader. No general JS authoring package or full cross-language profile. |

These counts overlap. An example of why they cannot be combined into
a completion percentage is D26. A single visibility window is demonstrated
and installed, yet the question of sharing the helper remains open.
D30 is a trial that required a separate native experiment.

## What the wheel exposes

The [surface survey](../../../sdk/python/experiments/inspect_surface.py)
found **32 declared exports** across the root and nine optional modules,
including two paint type aliases. The annotations led to 59 types with
195 distinct member names. CPython 3.11–3.15 agreed on these counts.
The same spelling can have different effects. The survey follows one
route per type and includes overloads, fields and inherited members.
It cannot prove reachability for every input, default or safe edit.
Use it to enumerate candidates for M12 without making private class
names part of a contract. [M12G](api-review.md) subsequently mapped
each export and receiver name to a [review or control](../../../sdk/python/harness/surface.md).

| Entry | Declared names | Revision or boundary to keep visible |
| --- | --- | --- |
| [nothing](../../../sdk/python/README.md#keep-a-working-drawing-and-hand-off-a-revision) | `Scene`, `Drawing`, `Source`, `render` | Keep live handles across a freeze. A snapshot owns NCF bytes and linked paths. The callback gets exact local seconds once per requested entry. Rendering calls N4 for a frozen standalone drawing. |
| [animation](../../../sdk/python/README.md#land-on-an-exact-cue-experimental) | `seconds`, `Spline` | Keep seconds between frames. Revise one contribution, then release to the underlying value. |
| [paint](graphics.md) | `solid`, `image`, `linear`, `radial`, `sweep`, `diamond`, `gradient`, `Paint`, `Fill` | Revise stops, stack order, stroke trim and brush settings. Check diamond and compound alignment at playback separately. |
| [timing](film-animation.md#timing-trial) | `beat`, `wait`, `parallel`, `sequence` | Calculate local starts and finishes against a deadline. The caller authors the tracks. |
| [exposure](film-animation.md#traditional-animation-and-exposures) | `Sheet` | Select a cel or clip its hold. A cel can still be a moving drawing. |
| [recipes](../../../sdk/python/README.md#try-the-experimental-recipes) | `during`, `Word`, `pages`, `cue`, `vertex_progress` | One visibility interval, supplied word times and breaks, or distances along one open polyline. Rebuild after changing inputs. |
| [typography](inspection.md#will-the-label-fit) | `measure` | N4 selects a face and shapes a line. Use `advance`, `draw` or `follow`. Reshape after a rename. |
| [edit](../../../sdk/python/README.md#layer-editable-shots-experimental) | `Shot`, `Composition`, `controls` | Layer equal-rate drawings, borrow handles for a dissolve, mask a stack or reuse matte art. Read one drawing's declared controls. |
| [timeline](project-time.md) | `Timeline` | Build rows, enable tracks, mark cues, revise windows, insert a gap, extract an independent edit or replace every direct use of a path. |
| [delivery](delivery.md) | `inspect`, `deliver` | Ask N4 for checked placements and dependencies. Stage a fresh folder and verify its receipt after moving. Acceptance stays with the owner. |

Also review the [installed starter and help](discovery.md), errors, type
annotations and return values. The [existing editor](../../../sdk/python/README.md)
shipped under `from n4 import Project` in this comparison. The
[current layout](../../../sdk/README.md) uses `nothing.editor` from dev22.
It opens projects, validates and writes supported source edits with
conflict checks. Its checkout-only attachment experiment and
the [JS editor kit](../../web/editor-kit/README.md) supply no additional
`nothing` authoring operations.

### Returned handles and primitives

| [Ring 1](../ring-1.md#access-today) | Available through the authoring surface | What remains with another owner |
| --- | --- | --- |
| [P01–P02](../ring-1.md#p01) | Shapes, paths, Booleans, fills, strokes, brushes, filters, spans, transforms, views, held and interpolated keys, actions and plays. [Rig handles](rigging.md) cover morphs, drives, poses, meshes, warps, skins, constraints, springs and corrections. | A live handle selects its own contribution. A loaded reader determines solved motion, layout and playback. The saved document has no Python object identity. |
| [P03–P04](../ring-1.md#p03) | Bounds, vertices, contours and keyed locators can survive a freeze. Omit both scene dimensions to inherit the viewport or give two positive finite values. | Standalone rendering requires a viewport. A capture preserves animation and external references. Copying its bytes cannot pin the referenced files. |
| [P05–P07](../ring-1.md#p05) | Ordered callback requests, exact parent-to-source mapping, flattened occurrence paths and source windows through N4. | No automatic callback execution on open. A complete inverse lookup needs the right revision and all paths. Visibility depends on evaluation. |
| [P08–P09](../ring-1.md#p08) | Explicit rendering and narrow native text measurement. | General evaluated properties, posed geometry and simulation history have no installed authoring query. A PNG cannot report the angle of a hidden joint. |
| [P10–P11](../ring-1.md#p10) | Local masks, mesh clips, compositing and gain tracks, plus project sound rows. | The renderer determines isolation and coverage. The mixer determines sample alignment and routing. N4 currently requires static gain for NCF sequences carrying sound. |
| [P12](../ring-1.md#p12) | Keep a fresh draft, an earlier snapshot and a replacement file set. Use the separate saved editor for an existing scene. | A proposal against received bytes, the right to accept it and a live editor undo step have different owners. |

[Control discovery](inspection.md#what-can-this-bird-do) asks what an
artist declared on a revision. [Measurement](runtime.md) asks what the
reader computed in a particular use. [The live editor](received-edits.md)
may have another revision altogether. M9 left D50 unclassified. After
testing cameras and markers, [M11](foundation.md#what-is-declared)
classified it as Declaration. The [current map](../ring-1.md#access-today)
separates P13 declarations, P14 line layout and P15 solved joint turns
from the twelve capabilities reviewed above.

## Findings from the installed package

### What does trim keep?

Two placements at 24 fps start at parent 0 with a half-second in-point.
Both show source frame 18 at parent 6. After the same edit they disagree.

```python
from nothing import Scene
from nothing.animation import seconds
from nothing.timeline import Timeline

cut = Timeline(160, 90, fps=24)
row = cut.place("sky.nothing", start=0, duration=24, source_start=12)
page = Scene(160, 90, fps=24)
layer = page.sequence("sky.nothing", start=0, duration=24,
                      source_start=seconds(1, 2))

for use in (row, layer):
    assert use.source_time(6).frame(fps=24) == 18
    use.trim(start=6)

assert row.source_time(6).frame(fps=24) == 18
assert layer.source_time(6).frame(fps=24) == 12
```

The [row](../../../sdk/python/tests/test_timeline.py) keeps the old end
and crops to [6,24). The [sequence](../../../sdk/python/tests/test_sequences.py)
keeps the duration and in-point, so it moves to [6,30). A checked
`Composition` placement has neither trim nor move. All three answer
`source_time`. Test how authors predict the edit before renaming any
operation or forcing the owners to behave alike.

### Where the author gets an answer

| Probe | Observed on dev20 | Review consequence |
| --- | --- | --- |
| Duration | Add disabled A2 [0,72) to the recut above. The last written row ends at 24. The film lasts 72. | The dev20 guide incorrectly used the last row. [Dev21](authoring-playback.md#fix-the-answer-at-the-point-of-use) uses the greatest exclusive end across all rows, including disabled tracks. |
| Discovery | Pass `collections.UserList([(0, 0), (6, 30)])` to `polyline` or a group's `x.linear`. Both annotations say `Sequence`. Both calls reject the wrapper. The second asks for at least two keys. An ordinary list works. | The type hints and repair message need to agree with the accepted inputs. No evidence yet for widening the accepted types. |
| Failure during composition | On a scene without fps, `during(scene, start=1)` and `cue(line, "!", start=1, active="red", idle="white")` reject before mutation. Creating the group or span first and then adding a hold fails after inserting it. The exclamation mark survives. | The helpers use [internal validation](compatibility.md#why-the-recipes-stay-experimental). Test whether an outside library can protect a caller's draft with documented calls. The individual calls succeeded or refused as specified. |
| Clipping | Freeze a circle with `backdrop_blur(1)` clipped by a named painted mesh. N4 rejects it directly and through a pass-through group. A clipped group with `blend_mode="normal"` around the blurred circle passes the reader. | [N4's check](../../format/src/ncf/rig.rs) is narrower than the writer. Isolation changes what the blur sees. Reader acceptance alone cannot establish an equivalent repair. |
| Source lookup | [Mist Cuts](domain-ledger.md#d09) yielded 17 placements and five uses of the drawing. Only four windows contain source 36. An unknown name produced an empty tuple. | A list of uses cannot distinguish a missing definition from an unused one. A checked open requires its dependencies. Keep the offline job visible. |
| Type measurement | The project-bound line exposes advance and can position visible runs. The CLI also returned cluster starts including spaces. | A third party can place separated pieces through Python. Reading all raw starts before placement still requires the native answer. |

## Disposition of the register

This is a cross-check of the [decision history](domain-ledger.md#decisions-by-id).
Read each row as a limit on the claim. The audit changes no disposition.
The first [21 proposals](station.md#what-ran) included executable controls
and sketches. Later work supplied some of the underlying capabilities.
The [film review](film-toolkit.md#two-productions) found only
`vertex_progress` among the optional film helpers in the two production
builders. Keep the retakes and the original production evidence distinct.

### Trial

| Decisions | What survived | Missing comparison or limit |
| --- | --- | --- |
| [D01](domain-ledger.md#d01), [D09](domain-ledger.md#d09), [D12](domain-ledger.md#d12) | Rows, slip and source lookup. | Chapter regeneration and exact inverse lookup after a cut still require author logic. Compare a checked open with a supplied complete report. |
| [D10](domain-ledger.md#d10) | Ordered sampling and a direct staging loop. | A lazy bake with failure attribution remains a sketch. The [direct loop](reconciliation-01.md#what-was-checked) retained the index and staged prefix. |
| [D22](domain-ledger.md#d22), [D25](domain-ledger.md#d25), [D42](domain-ledger.md#d42), [D43](domain-ledger.md#d43) | Timed words, measured lines, movable pieces and path layout. | Authors supply identity, breaks, timing and revised layout. Unsafe splits and automatic reflow remain separate. |
| [D30](domain-ledger.md#d30) | The private native probe read one placed swing. | No wheel query. Compare two occurrences and a revised pre-trim history. |
| [D31](domain-ledger.md#d31), [D33](domain-ledger.md#d33), [D35](domain-ledger.md#d35) | Nested timing, centered dissolves and cel holds. | Compare ordinary spans, explicit overlaps and a cursor. Keep the handle, coverage and sheet clocks distinct. |
| [D37](domain-ledger.md#d37), [D40](domain-ledger.md#d40), [D41](domain-ledger.md#d41) | Saved camera selector, text copy and inherited type size. | A view switch keeps the scene clock. Text ownership and shaping still determine the result. |
| [D44](domain-ledger.md#d44), [D45](domain-ledger.md#d45), [D50](domain-ledger.md#d50) | Saved actions and plays, per-copy direction and declaration lookup. | Direct one retained play or delay all its action's plays on a copy. A received occurrence needs a different selector. |
| [D46](domain-ledger.md#d46), [D47](domain-ledger.md#d47) | One mask over a stack and two uses of one matte source. | A live relationship to another placed layer remains D23. |
| [D48](domain-ledger.md#d48), [D49](domain-ledger.md#d49) | Checked delivery and vertex progress. | A receipt cannot approve a revision. An edited polyline needs a fresh distance calculation. |

### Investigate

| Decisions | What the old summary could hide | Deciding observation |
| --- | --- | --- |
| [D04](domain-ledger.md#d04), [D21](domain-ledger.md#d21) | The [rig trial](rig-trial.md) already changed Wren, inserted 12 Arcade and 9 map drawings, moved the corrected column and repaired two moving contacts. | Removing an entire part can preserve a complete-looking grid. A revised generated correction can lose evidence of ownership. Try selection and retained records before new syntax. |
| [D14](domain-ledger.md#d14) | A shorter sign and a retimed sign can have identical cuts. | Check the last nine full-width frames and whether a second track forces a shared policy. |
| [D17](domain-ledger.md#d17) | The operator noticed missing and duplicate numbers, including a picture the edit never showed. | Compare with a second producer's inventory. A playable cut alone cannot verify the take. |
| [D19](domain-ledger.md#d19) | A sibling drawing and `replace_source` protected the booked spot. Both direct uses change when the path occurs twice. | Require one received use to diverge, then edit the original. Keep derived naming and source independence separate. |
| [D26](domain-ledger.md#d26) | `during` is already installed. Two gates can duplicate the drawing and leave a stale fade. | Compare one parent hold, two intervals and a rejected write against a caller-owned draft. |
| [D28](domain-ledger.md#d28) | The original failure predates the current [follow constraint](../../../sdk/python/README.md#reach-for-a-moving-target-experimental). | Move the saved button, then resize it. A pivot and an edge can diverge. |

### Local and redirected

| Decisions | Keep with the current owner | Reopen on |
| --- | --- | --- |
| [D02](domain-ledger.md#d02), [D15](domain-ledger.md#d15), [D16](domain-ledger.md#d16), [D32](domain-ledger.md#d32), [D36](domain-ledger.md#d36) | Producer chooses paired frames, a capture, wrapping, redirected analytic motion and stable choices. | A second producer must preserve the same slip, replay, continuity or identity through handoff. |
| [D03](domain-ledger.md#d03), [D06](domain-ledger.md#d06), [D20](domain-ledger.md#d20), [D38](domain-ledger.md#d38), [D39](domain-ledger.md#d39) | The author chooses meter, chart, reveal pairing, framing and inset. Use existing geometry, tracks and placements. | A required relationship is lost in received artwork. |
| [D05](domain-ledger.md#d05), [D11](domain-ledger.md#d11), [D13](domain-ledger.md#d13), [D27](domain-ledger.md#d27), [D29](domain-ledger.md#d29), [D34](domain-ledger.md#d34) | The author directs entrances, stagger, marker projection policy, relative cues, curve choices and selection of a received play. | Explicit keys, native projection or a local selection repeatedly fail the same revision. |
| [D07](domain-ledger.md#d07), [D18](domain-ledger.md#d18), [D24](domain-ledger.md#d24) | The producer supplies replacement inputs, roles and batch IDs. | Another producer must exchange the same identity or inventory. |
| [D08](domain-ledger.md#d08), [D23](domain-ledger.md#d23) | Redirect durable approval to the host and a live placed matte to the format and evaluator. | Require a predecessor check across writers or a dependency across independently edited placements. |

### Fourteen terms without a decision

These are evidence and ownership observations. A new ID needs a real
choice about responsibility.

| Terms | Route and remaining question |
| --- | --- |
| Cover frame, still export, frame rate conversion | Request an instant or render a frozen scene. The producer or decoder selects the actual source picture across rates. |
| Follow a path, editable text | Saved locators and literal copy are available. Retain as controls for attachment and revision. |
| Shared definition edit | The existing editor can change both uses. A stale application and a live undo history belong to the writer and the session. |
| Reading pause, view quilt | The two reserved jobs worked with external analysis and keyed packing. No shared helper needed. |
| Cancel a replacement, range render | One operator canceled a job. Range accounting per admitted request is partial. A synchronous PNG batch has a different contract. |
| Ripple trim | No demonstration of moving **only selected** downstream rows. Native ripple already moves all starts at or beyond the old end. Compare with explicit scheduling in M10A. |
| Match cut | No demonstration of the director's judgment. [Footage inspection](../research/video-editor/source-footage-inspection.md) can supply evidence for it. |
| Backdrop refraction, coalescence | Both were undemonstrated at M9. [M11](foundation.md#when-two-windows-touch) joined two glass rims in N4. Refraction stays with the [renderer proposal](../rfcs/0016-programmable-rendering.md). |

The last three rows account for all four missing demonstrations.
[Production-only terms](inventory.md) also need an owner. Lower thirds,
line boil, gate weave, split edits, room tone and handles can start with
a recipe. Multiply, screen, shadows, blur and brushes have related
authoring paths. Screen and additive blending differ. Check exact picture
semantics before claiming an effect. Depth, shutter, spatial filters,
analog signal and display effects belong with the renderer. Mixing,
stems, loudness and true peak belong with audio tools. The
[case index](../archetype-index.md) gives every heading its own test.

## Original briefs revisited

Keep the original [15 jobs](jobs.md), [two reserved jobs](reserve.md)
and [evidence grades](routes.md). Later films often answer a narrower
question. They cannot retroactively complete an independent handoff.

Of the [five original models](study.md#stage-3-protocol), Python values
and a script-owned draft now work together. An explicit performance can
survive as actions and tracks. The live host remains a separate editor.
A producer can answer on its own clock, while a film still consumes
ordinary saved drawings or media. This leaves [participation in time](design.md#what-should-someone-be-able-to-do)
less complete than drawing construction.

| Jobs | What we learned | What would still count as new evidence |
| --- | --- | --- |
| J01–02 · Chart | The transparent still and editable construction had separate controls. | Another designer changes one count and checks the reopened chart against the still. Defer a chart library. |
| J03–05 · Wave, title and pointer | Ordered sampling, editable copy, held exit and edge attachments work. [Station](../../../sdk/python/experiments/station/README.md) and [the five edits](five-edits.md) test related revisions. | Try the [unrelated author's helper](../todos/sdk.md#can-an-outside-author-build-the-same-tool) and the saved-button comparison. |
| J06–07 · Two arrows | A shared paint edit works. An isolated reference can be prepared. The [retail revision](pip.md#change-the-label-again) had generator access. | Localize one received occurrence and preserve intervening work. Verify the next geometry edit and undo separately. |
| J08–09 · Batch and badges | [Station controls](station.md#what-ran) distinguished 100 IDs and missing roles. | No 100-movie recovery run. Defer until an independent batch producer needs the guarantee. |
| J10–11 · Pose grid and contact | [Checkout repairs](rig-trial.md) proved more than the original arithmetic. | A second tool must recognize incomplete or altered art without relying on knowledge of the fixture. |
| J12–13 · Swing and source lookup | One [native swing](runtime.md) and the [Mist Cuts lookup](reconciliation-01.md#what-was-checked) worked. | Two trims with different prior motion and a report whose completeness is known offline. |
| J14–15 · External render and replacement | A prepared movie played offline. A [separate operator](../../../sdk/python/experiments/replacement/README.md) handled stale results, cancellation and replay. [Stellar Parallax](delivery.md) consumed an external movie twice. | Test real work counts, changed bytes at one path, unselected missing inputs and cold seeks. An accepted film must still open without the producer. |
| H01–02 · Pause and quilt | [The withheld controls](round-01/review.md) restored the removed interval and validated all 132 crops. | Physical display review and imported creative judgment remain outside the SDK claim. |

## What would reopen the other discussions?

The [seven discussions](shared-sdk.md) remain traceable independently
of the domain decisions.

- **Linked art and components.** Three intact files already worked under
  placement direction and a parent morph. Keep functions and reusable
  factories in Python. Reopen [typed placement inputs](../../../ncf/rfcs/placement-inputs/README.md)
  only for new copy supplied without the generator that must keep future
  shared edits. The [text animator](../../../ncf/rfcs/text-animator.md)
  has a separate test for editable layout-driven movement.
- **Inspection and the editor.** Prefer retained handles, frozen declarations,
  occurrence inspection and narrow native answers. A general draft tree
  needs another inaccessible fact. [RFC 0017](../rfcs/0017-scripted-edits.md)
  leaves a live Python cursor open if an owner-applied suggestion cannot
  preserve the intended target or undo history.
- **Runtime.** Keep direct sampling, a prepared take and explicit acceptance
  as controls for [scripted sources](../rfcs/0015-scripted-sources.md).
  Compare a retained worker or binding only with a measured workload.
  Long simulations, sustained pixel transfers and variable-rate footage
  still need a production brief.
- **Language design and parity.** Preserve the [18 cases and precision regression](authoring-review.md).
  Keep [native-language builders](authoring-core.md) as the baseline.
  A general JS authoring SDK, shared builder, expanded generation, PyO3
  or WASM needs a consumer or recurring cost. [Optional JSX](ergonomics.md)
  must beat direct calls and local nesting while preserving diagnostics.
  The [JAnim and Motion Canvas study](direction/README.md) remains a
  comparison of authoring models.
- **Spatial and shader work.** Preserve the [lost spatial relationship](stellar-parallax.md#what-the-reader-could-miss)
  as a test for trial syntax. Keep programmable paint and effects with the
  [rendering effort](../rfcs/0016-programmable-rendering.md). Neither a
  projection helper nor a new source callback grants a shader access to
  the surrounding picture.

## Recheck the audit

Use the [M8 wheel and optimized CLI](artist-handoff.md#release-scope)
as the baseline. All 32 files under its two import packages matched
the local package sources. This file count happens to equal the export
count. From N4, with that wheel installed and the [reference tool](../../../sdk/python/parity/README.md)
prepared, run the following.

```sh
python -IB wg/sdk-harness/check_ledger.py
python -IB ../sdk/python/experiments/inspect_surface.py
python -IB -m unittest discover -s ../sdk/python/tests
python -IB -m unittest discover -s ../sdk/python/experiments/station
export PATH="$PWD/target/release:$PATH"
export N4_BIN="$PWD/target/release/n4"
python -IB -m unittest discover -s ../sdk/python/examples
python -IB -m unittest discover -s ../sdk/python/parity
PYTHONPATH="$PWD/../sdk/python" python -B -m unittest discover -s ../sdk/python/experiments/rig
# With Pillow available alongside the wheel
PYTHONPATH="$PWD/../sdk/python/examples" python -B -m unittest discover -s ../sdk/python/experiments/replacement
```

On CPython 3.13.11 and macOS with Apple Silicon and Metal, 246 unit,
12 Station, 88 example and 65 parity checks passed. The 16 checkout
rig checks also passed using their separate [research dependencies](../../../sdk/python/experiments/rig/README.md).
They do not establish wheel access to the repair tools. Five
[replacement checks](../../../sdk/python/experiments/replacement/test_replacement.py)
passed with Pillow 13.0.0. The earlier
paired-language and production runs are linked evidence. M9 did not
repeat those film renders or conduct the [artist session](artist-handoff.md).
