# What the libnothing alpha can author

**M6F · Internal profile reviewed 16 December 2026 · Private build `0.9.9.dev15`**
· [Doctrine](design.md) · [Milestones](milestones.md) · [Run the audit](../../../sdk/python/parity/README.md)

**Continue to project authoring and time mapping.** Every operation in
the reviewed structural inventory has an example. Three authoring gaps
survived that test in dev14. All three have a consumer path and a
regression check in dev15. Keep the profile internal. This review leaves
full semantic coverage, artist adoption and public support open.

The limits below describe dev15. See [M14C](../../../sdk/parity/semantics.md#regression-results)
for the later playback and writer checks.

## Scope

The target is new, editable NCF from documented Python calls. The
[NCF specification](../../../ncf/spec/README.md) defines meaning. The
[resolved model](../../../ncf/spec/type-model.md) supplies structure.
The [ledger](../../../sdk/python/parity/coverage.txt) records what public
examples emitted, including implicit output. Each row is one observation.

| Profile | Evidence | Qualification |
| --- | --- | --- |
| Level 1 | 747 of 747 rows. 50 elements, 141 child relationships, 226 fields, 70 choices, 151 tracks and 109 morph targets. | Includes [character and rig motion](../../../ncf/spec/README.md#character-and-rig-motion). Check value grammars, conditional defaults, editable relationships and samples independently. |
| [Approved Level 2 brushes](../../../ncf/spec/README.md#level-2) | 26 of 26 additional rows. Ten fields, six choices and ten tracks. | The six rules cover tonal PNG ink, width profiles, protected ends, closure beyond one lap, progressive reveal and scatter. Alpha content and lap extent can change meaning without adding any field. Keep the [picture controls](../../../sdk/python/parity/test_pictures.py). |
| Spatial trial | 44 excluded rows, listed separately. | Includes plane placement, metric scale and perspective camera members. [Focus behavior](../../../ncf/spec/perspective-camera-optics.md) is ratified. The [source syntax](../../../ncf/rfcs/spatial-cameras.md) remains in trial. Baked 2D keys lose the editable relation. |

The [adapter](../../../sdk/python/parity/model.mjs) resolves the same
model with and without trial members. The [report](../../../sdk/python/parity/report.py)
compares the two inventories, including trial fields on existing owners.
Any change to either list requires review. Keep the small Level 2
mapping visible until the format specifies levels mechanically. Maintain
the [Python choices](../../../sdk/python/parity/choices.py) against the
supported owners only. None of this machinery runs in an installed wheel.

## What escaped the count

| Author's edit | Why the earlier example passed | New check |
| --- | --- | --- |
| Reuse a drawing in landscape and portrait. | A fixed integer canvas exercised both size fields. | Omit both with `n.Scene(fps=24)` or supply two positive finite scene dimensions. Reject a single dimension. Require a known viewport for standalone rendering. A 120.25 × 96.5 drawing retains those units and renders to 121 × 97 pixels. [Scene](../../../sdk/python/tests/test_scene.py) · [Dissolve](../../../sdk/python/tests/test_edit.py) |
| Lock only the horizontal camera center. | A pair of numbers exercised both coordinates. | `scene.camera("pan", center=(12, None))` leaves the other axis to the enclosing viewport until its first key. One saved reference matched explicit controls at 160 × 90 and 90 × 160 in seek order 4, 0, 8, 4. [Camera](../../../sdk/python/tests/test_cameras.py) |
| Extend a route and move its pin at the cut. | Fixed geometry exercised the vertex and distance tracks. | Author the held geometry change first. The base must fit the original contour. A keyed value or morph target must fit at least one authored single contour. Only a closed contour permits laps. [Locator cases](../../../sdk/python/tests/test_contours.py) · [Handoff](../../../sdk/python/parity/test_locator.py) |

The [native picture check](../../../sdk/python/parity/test_pictures.py)
places the pin on the new third point at frame 12. Frames 12, 11 and
12 match separate drawings with explicit coordinates. Move the pin to
that point at 11 and the file passes `nothing check` on this build. Rendering
11 with `--strict` rejects it. A Python check against all authored shapes
cannot know which one a different clock selects. Keep evaluation with Nothing.

## Where the promises stop

- [Audio probes](../../../sdk/python/parity/test_audio.py) use silence.
  NCF can store animated gain. Nothing requires static gain for sequences
  carrying audio, including their enclosing sequences. Audio-only NCF
  references use stereo 48 kHz PCM WAV. A half-sample slip failed and
  a one-sample slip passed. Changing only the resource to mono or
  44.1 kHz failed. The film's Opus track was a project audio row.
- [Graphics](graphics.md#evidence-and-limits) retains reader versus
  render differences for diamond ramps and compound stroke alignment.
  [Rigging](rigging.md#limits) records a Metal shader failure with one
  nine-stop gradient. These are open renderer cases. No general stop
  limit follows. Standalone preview also needs a known viewport and
  cannot provide a project asset root.
- The [film replay](stellar-parallax.md) used the same local timeline
  writer and prepared media as dev14. It exercised reused placements,
  source in-points, 50 caption rows, ruler markers and sound offsets.
  Handwritten assembly, asset preparation, merging edits into received
  files, host approval and trial spatial authoring remain separate jobs.
  The [editor](compatibility.md#what-an-author-can-depend-on) retains
  its own import and file ownership.

## Installed evidence

The [private package checks](../../RELEASING.md#libnothing-and-the-runtime-version)
compared the wheel and source archive with this working tree. Rebuilding
the wheel offline from the archive with uv 0.9.26 reproduced every byte.
Native release 0.9.8 served as a numbering reference. This trial
neither reserves a version nor establishes release ancestry.

| Local check | Result |
| --- | --- |
| Fresh offline installs on macOS, CPython 3.11.14, 3.12.12, 3.13.11, 3.14.2 and 3.15.2 | Per interpreter, 362 checks passed across release metadata (3), producer (215), installed package (3), recipes (36), Station (12), parity (52) and native films (41). Six original editor tests also passed on each. Five additional replacement checks passed on 3.13 with Pillow available to the experiment. |
| Discovery and typing | All 31 installed guide programs ran. Pyright checked the producer, those programs and the production scripts. The [M6E handoff](usability.md) remains the independent discovery evidence. |
| Upgrade and rollback on 3.13 | Installed `0.0.1a1` → dev14 → dev15 → dev14 → `0.0.1a1`. Six editor tests passed at each step. Only the earlier editor remained at the final step. |
| Older interpreters | On 3.9.6 and 3.10.19 pip refused the new wheel. The installed `0.0.1a1` editor retained all six passing checks. |
| Native checks | 77 format and 132 editor tests passed. The 52 parity checks include 32 picture tests. Native rendering ran on Apple silicon. Other devices and operating systems remain unverified here. |
| Production replay | Both 57-file projects matched dev14 byte for byte. Sixteen strict picture requests checked the original, excerpt and isolated crossing revision. Sound offsets were checked in the rows. This replay did not re-export the full film or establish audio sample equivalence. |

Wheel SHA-256 `28f3ef5130ba7062cdfcba40306e642eaee60167a859edb6ce507fadd7a2f851`

Source archive SHA-256 `a435bfd040793cee5fe95c118a985621bc989a06f247918450dee7a74f1a369d`

Reopen this decision when the resolved model or prose changes, a supported
edit requires a private API or manual XML, or a receiving tool loses a
promised relationship. Preserve the smallest failing case alongside the
production that exposed it. [Next controls](milestones.md#controls-carried-forward)
