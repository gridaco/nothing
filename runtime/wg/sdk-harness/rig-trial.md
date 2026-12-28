# What three rig edits teach us about Ring 1

**Evidence for review · 15 December 2026.** No ratification, new public
API or format change. [Reproduce the experiment](../../../sdk/python/experiments/rig/README.md)
or return to [P12 · Revise a document](../ring-1.md#p12).

**A valid file can play identically and still lose the next edit.** In
the folding map, renaming one control and every ordinary target passed
Nothing validation. Both readers reproduced all eight requested pictures.
The next attempt to rebind the ticket refused the registration because
the generated targets had changed names. That refusal protected the
artist's edit. It also sets a useful limit on what a general source
editor can promise.

## The smallest shared operation

Keep [P12](../ring-1.md#p12) under review as three separable obligations.
The names below describe behavior. They leave packaging and spelling open.

| Responsibility | Input and result | Who can refuse |
| --- | --- | --- |
| Inspect the source | Given one saved document in its project, capture immutable bytes, document identity and locations valid in those bytes. | The reader rejects invalid input. The tool asks for a new selection when evidence is missing. |
| Prepare a proposal | A domain operation supplies a complete candidate against the original. Retain both versions. Show the diff and allow project validation without writing. | The tool can reject an unsafe interpretation of valid source. The reader can reject the result. |
| Accept a proposal | The host compares the selected source to the original, validates the candidate in context and replaces the document as one operation. An unchanged candidate checks freshness and skips replacement. | A conflicting revision invalidates the proposal. A stale tool may inspect its diff but cannot overwrite the newer work. |

This experiment used exact bytes for the revision check. A source line
helps a reviewer locate a drawing. It cannot identify that drawing in a
later revision. The common proposal carries neither XML objects nor an
instruction for the player to execute. The host decides when to save.

The competing baseline is short. The [existing writer](../../../sdk/python/src/nothing/editor.py)
already lets a caller assign a whole scene to `scene.source`, validate
and write it. Its per-attribute helper cannot express Wren's temporary
broken references. The whole-source path can. The extra value of the
[trial wrapper](../../../sdk/python/experiments/rig/revision.py) is keeping
a reviewable candidate tied to its original after the caller puts the
editor aside. Immediate, single-author work can still use the simpler
path. This evidence does not justify a new transaction framework.

## 1. Wren establishes the baseline

In a copy of the [indexed film](../../examples/wren/README.md), rename
`knee-L-depth` to `knee-L-profile`. The source contains one declaration
and 21 targets on three anonymous paths. The trial found seven on each
path. Changing just the declaration produced well-formed XML that Nothing
refused both on check and on save. Changing all 22 values passed.
Renaming back recovered the original bytes.

A literal string replacement also succeeds on the untouched file. Add a
comment and host fields containing the old spelling and use a character
reference in the declaration. Now a text replacement misses the declaration
and edits unrelated data. The [test](../../../sdk/python/experiments/rig/test_wren.py)
resolves the element and attribute first. Unrelated bytes survive.

Each reader compared 30 requests including frames 0–23, 94, 210, 218,
287 and repeats of 18 and 0. Every corresponding RGBA frame matched.
Zeroing the drive weights changed 15,794 Nothing pixels and 18,915 preview
pixels at frame 18. The test can detect lost motion. A general rename
remains unproven. This operation refuses bounded inputs, extra dependencies
and unsupported target owners.

## 2. The pose grid needs a selection the document cannot supply

The [earlier study](../../../ncf/rfcs/parameter-grids/README.md#when-to-resume)
moved an existing stop. Here the receiver first **inserts** a column
into an independently edited 3 × 3 point grid. The handoff is scripted.
Artist A changes the upper-right corner by (+8, −8), adds a note, renames
17 helpers, reverses their declarations and reverses one product pair.
The receiver gets the scene and media in a fresh directory. The caller
identifies the two controls and the expected parts. The receiver has
no original drawing table or list of helper names.

| Received artwork | Selected parts | New drawings at ¼ | Point pairs checked |
| --- | --- | ---: | ---: |
| Arcade | Face, fringe, back hair, far ear | 12 | 603 |
| Folding map | Shadow, paper, route | 9 | 87 |

For each new pair the check computes (3 × left + right) / 4 using exact
fractions of the **received** points. The corner change contributes
(+2, −2) to the upper inserted drawing. All original targets survive.
At five poses per subject, insertion changed zero pixels within each
reader. Switching the independent blink or beacon at the same pose
did change pixels.

Artist B adjusts ear point 5 by (−8, −8) or route point 5 by (+12, −12).
A fresh process moves the column from ¼ to ⅓. The diff changes one
number in the remap, preserving both corrections and comments. The map
at the new stop exactly reproduces its corrected picture at the old stop.
Arcade's body also reads the raw turn input, so the test compares the
corrected ear point at the new stop instead. Reapplying the move leaves
the bytes and file identity unchanged.

**A rectangle check has a blind spot.** Delete one target and the
incomplete owner is visible. Delete every target from the shadow and the
remaining owners still form complete grids. Both are valid NCF. Only
an independent expectation catches the second loss. The
[fixture selections](../../../sdk/python/experiments/rig/grid_case.py) use
known artwork, mesh references and paint details. They stand in for
artist confirmation and are fragile under redesign. The
[refusal tests](../../../sdk/python/experiments/rig/test_grid.py) also cover
ambiguous remaps and unrelated uses of a product. Keep the roster and
the policy for incomplete grids in [D04](tools-authoring.md#pose-grid).

## 3. Mesh repair needs evidence of ownership

[The mesh trial](../../../sdk/python/experiments/rig/mesh_case.py) reuses
the [private two-point solver and registration](../../../sdk/python/experiments/attachment/README.md).
It passes the resulting bytes through the same proposal and host as
Wren and the grid. Each repair process starts with only the scene and
textures. Both paintings can change. A second repair replaces the
previous correction. Replaying unchanged inputs skips the write.

| Check | Stale gap | Following only the host | Both points after each repair |
| --- | ---: | ---: | ---: |
| Triangle, 11 frames and 5 control values | 2.5 | 0 | 0 |
| Ticket, 21 frames and 25 control pairs | 55.57 | 14.42 | 0 |

Values are peak distances in local units. At frame 20 the folded map
contributes (−40, +16) and the ticket's own flex contributes (−8, +12)
to its correction. A common pan cancels. The
[independent checker](../../../sdk/python/experiments/attachment/contact.py)
uses hand-derived vertex weights. Both repairs matched the hand-authored
pictures across the seven-version comparison, 98 requests per reader.
Removing registration metadata preserved playback and lost rebinding.

The deliberate `fold` → `crease` counterexample bypassed the narrow Wren
operation on a copy. It updated one declaration and two ordinary targets.
The binding checksum covers generated translations keyed by control name.
Blindly updating that checksum would claim ownership of changes the
tool has never reviewed. The [mesh tests](../../../sdk/python/experiments/rig/test_mesh.py)
require refusal on this conflict, an edited generated value and a stale
preview. Link repair to the owner of the binding in
[D21](tools-authoring.md#mesh-pin). Native validation cannot supply that proof.

## Where this leaves the design

- **Keep testing in Ring 1.** Project-aware inspection, byte-preserving
  edits against one revision, preview, validation and an explicit host
  decision. Two operations used a temporary source index. Mesh supplied
  finished bytes. A universal mutable tree has yet to earn its cost.
- **Keep in domain libraries.** Drive recognition, complete rectangular
  grids, interpolation, two-point geometry, topology checks and the
  rules for replacing generated output. Ordinary Level 1 played the results.
- **Leave with the caller.** Selection of the intended parts, approval,
  conflict resolution, persistence and re-selection after a redraw.
  A single-scene byte comparison cannot certify external files, an
  editor's unsaved draft or approval of an earlier project snapshot.
- **Still open.** This checkout trial used the old Python package as a
  replaceable host adapter. It makes no decision about Python versus
  Rust bindings, distribution or a runtime document API. It exercised
  saved source and pictures. Placed property measurement under
  [P08](../ring-1.md#p08) remains a separate question.

## A receiving author tried the refusals

A separate agent received two altered scenes, their media, the expected
parts and the trial guide. It had no implementation or reference drawings.
Both scenes passed Nothing validation. Both tools refused before producing a diff.

- **Paper.** We removed all twelve shadow targets. The first diagnostic
  listed the two surviving owner lines. The reviewer had to inspect the
  file to find the empty shadow. We changed the trial to name the role,
  source line and missing count, tested this on the base grid and added
  the missing move example to the guide.
- **Ticket.** We changed the generated fold translation from −40 to −39.
  The reviewer's own geometry check identified the one-unit horizontal
  discrepancy. The tool could only identify the changed group. A checksum
  can detect a conflict but cannot reconstruct the old value or tell us
  whether the artist intended the offset.

Neither file alone decides what should be restored. The useful next
comparison is an explicit selection plus an earlier accepted copy versus
a companion record that carries just enough evidence to explain the
conflict. Keep [grid editing](https://github.com/gridaco/nothing/issues/198)
and [mesh adoption](https://github.com/gridaco/nothing/issues/201) deferred
until their documented installation and handoff conditions are met.

**M10E follow-up.** The [repair comparison](received-artwork.md#repair-after-another-edit)
recovered both scenes after independent edits and identified the minimum
evidence used in these fixtures. The solver still lives in the checkout.

## Reproduction record

The 15 December 2026 run used a private checkout with this experiment,
Python 3.13, Pillow 12.3.0, the release Nothing CLI and `rig_frame` on Apple
silicon, and release `ncf-preview`. Each painter is compared to itself.
Negative controls exercise specific poses. Sample agreement makes no
promise about every frame. See the [commands and limits](../../../sdk/python/experiments/rig/README.md).
