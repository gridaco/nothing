# Moving a column after another artist edits the scene

**Completed study for [RFC #198](https://github.com/gridaco/nothing/issues/198) · 2026-12-14.** The second edit survived a source-only handoff on a painted head and a folding map. The [decision](README.md#decision) keeps ordinary Level 1 and [defers implementation](README.md#when-to-resume).

“SDK” in these results and the `sdk-*` filenames identifies the local Python experiment that generates and reopens the remapped recipe. The experiment ran independently of the N4 Python package.

[Reproduce the comparisons](#reproduce) · [Authoring brief](trial.md) · [Format doctrine](../../DOCTRINE.md#what-a-document-represents)

## What changed hands

[Arcade](arcade.py) uses the existing 30 PNG layers. Four owners share turn and pitch. Three are warps for the back hair, face and fringe. The fourth is the far ear mesh. The nine views use the existing [portrait study](../rig-primitives/portrait/README.md) for the face and authored 2D deformations for the other parts. Blink, jaw, tilt and springs retain their original controls. The [map](fold.py) has two crease inputs, three contours for the paper, route and shadow, and an independent beacon.

For each subject, insert a column at x = 0.25 by interpolating the existing drawings. At the top of that column, move the ear rim by (−8, −8) or a bend in the route by (+12, −12). Give the exported SDK scene and ordinary media to an independent agent acting as the receiving artist. Ask it to identify the shared controls, change one other point, add a note and explain how to relocate the column. The agent had no generator, sidecar, prior scene or grid instructions beyond the editing brief.

| Observation | Arcade | Map |
| --- | --- | --- |
| Owners recovered | All 4 | All 3 |
| Receiving artist's edit, zero-based | Fringe point 31 from (490.2475, 321.2) to (490.2475, 331.2) | Shadow point 3 from (395.75, 56.5) to (405.75, 56.5) |
| Earlier edit preserved | Ear point 5 | Route point 5 |
| Source after reopening | 48 drawings and the comment retained | 36 drawings and the comment retained |

The receiver used the readable generated IDs. [The replay](handoff.py) reproduces those two SDK edits byte for byte and applies the same changes to the other representations. Only the SDK files went through the independent agent. This measures source edits and recovery, with no estimate of human editing time.

In a fresh process, [the editor](reopen.py) follows products back through their piecewise-linear input curves, checks every address and reports the owner and line for each drawing. A no-op save reproduced every byte. Moving the column to one third changed one number on the x remap in both files.

```diff
-    <morph id="index-x"><drive morph="turn" weight-at="-1 0 0.25 1" weight="0 1 2 3"/></morph>
+    <morph id="index-x"><drive morph="turn" weight-at="-1 0 0.3333333333333333 1" weight="0 1 2 3"/></morph>
```

The source patch is local. Its visible effect depends on the rest of the rig. Following the moved drawing from x = 0.25 to x = ⅓ reproduces the whole map. Arcade's selected grid values follow the column too, but body and ear groups also read the raw turn. Comparing the two head frames as if the entire rig had been retimed would give the wrong result.

## Cost in the document

All three versions use the same [drawings and edits](examples.py). The ordinary version gives a stop a local linear drive with support only to its neighbors. The SDK adds a drive per axis to map stop values to consecutive integers. The experimental table stores named rows and columns. Counts below include one control per drive, product or table and exclude the two common input morphs.

| 3 × 3 representation | Shared controls | Insert a column, shared declarations touched | Later move | Arcade bytes | Map bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ordinary Level 1 | 6 drives + 9 products | 4 added, 2 changed | 3 attributes | 82,927 | 8,474 |
| SDK → Level 1 | 8 drives + 9 products | 4 added, 2 changed | 1 attribute | 83,115 | 8,656 |
| Direct table | 1 grid | 1 changed, two axis lists | 1 attribute | 82,165 | 7,589 |

Bytes cover the complete generated XML at identical indentation, excluding media. The name lengths and formatting affect the totals. Direct syntax saves about 1.1% over the SDK for Arcade and 12.3% for the map. Each version adds **12 drawings for Arcade and 9 for the map**. No existing drawing changes on insertion. A corner or neutral correction changes one point pair in one drawing. Relocating a stop changes no drawings. The table reduces setup work in the source. A tool can automate the same work for Level 1.

## Comparing the results

- **Original take.** Holding the new pitch input at zero in the SDK version reproduced all 96 frames of the original Arcade preview byte for byte. This checks the original turn and performance. The nine drawings are a 2D authoring study and give no anatomical accuracy guarantee.
- [Coordinate checks](numeric.py) reproduced the four [dot](dot.nothing) positions before and after the edit. A proxy contour carries the cheek, ear and route points in local coordinates. An independent rational calculation checked 238 input combinations at each of six stages. The largest absolute error across the direct formula and both ordinary encodings in preview and N4 headless was under 1.14 × 10⁻¹³ local units (tolerance 10⁻⁹). Inputs include exact stops, clamped extremes, midpoints, ±10⁻⁶ beside the new breakpoints, host tracks and backward seeks. The cheek change (+8, −8) contributed (+2, −2) at the midpoint, also with an independent four-unit blink offset.
- [Picture checks](pictures.py) sampled 35 states per subject per renderer at frame 0 with host overrides. The [direct interpreter](table.py) evaluates just the enclosing cell, then hands one constant target per owner to the painter while keeping the original texture grid. Its separate full Level 1 export was byte-identical to the ordinary recipe, so that duplicate was rendered once. The SDK, ordinary and directly evaluated versions matched exactly at all 140 subject, state and renderer combinations. Each comparison uses the same painter on both sides. Both renderers retained the other eight views after the corner edit. Insertion preserved both tested samples. The head expression check combines blink, mouth and jaw.
- [Source checks](handoff.py) replaced all helper IDs, reversed declaration order, added an independent two-drive product using the same input axes and embedded a quoted `weight-at` example inside a host note. The SDK recovered the rectangle and changed only the intended number. The plain recipe's recognizer declined the extra pair of drives as ambiguous. Its graph lacks the SDK's two intermediate index mappings. A new product consuming a grid helper also stopped the SDK edit. The edited and unedited reordered files were checked in each painter at one third.

## Failure modes and scope

[Thirteen reader controls](diagnostics.py) show where ordinary source loses an expectation. Removing the upper-right dot target is legal. At (1, 1) the dot moves from (56, 24) to the basis (40, 40). Removing only its y value gives (56, 40). A duplicate product under another ID can double the offset to (72, 8). A sparse correction can be intentional. The [editor](reopen.py) flags an incomplete points table and refuses to infer the missing value. A direct table can require completeness wherever it is read.

Both strict readers report locations for duplicate targets, unknown IDs, wrong point counts, illegal driven properties, timeline crossings and cycles. Both accept the tested legacy host labels and reject the proposed `morph-grid` at line 6, column 5. Any future syntax would need an ordinary export and protections for existing host fields. Export preserves the sampled result but loses the explicit completeness rule and names as first-class addresses.

This is a study of complete, rectangular, two-input tables of points. The source recognizer assumes an already validated scene, an artist-selected input and one matching graph. It can validate structure but cannot infer the artist's intent from arbitrary equivalent curves. A sparse corrective that looks like a full grid still needs the artist's confirmation. The direct interpreter covers the study subset. Full reader integration, other property kinds, higher dimensions, sparse and curved interpolation are untested.

[Cubism](https://docs.live2d.com/en/cubism-editor-tutorials/xy/) generates diagonal forms for artists to refine. [Harmony](https://docs.toonboom.com/help/harmony-27/premium/reference/dialog-box/grid-wizard-dialog-box.html) associates poses with a two-axis controller using a pose database. These precedents support an authoring interface. Neither establishes an interchange requirement for NCF. Keep projection, anatomical construction and drawing generation in authoring tools. Revisit format syntax if independent tools repeatedly need to preserve membership or completeness beyond what the generated graph conveys.

## Reproduce

The run used the readers at `37f8dc5b`, Python 3.12 for the study and Pillow 10.4 with NumPy 1.26 for pixel comparisons on an Apple M2 Pro. Use Python 3.10 or later. Prepare the [preview](../../tools/ncf-preview/README.md#first-build) and [N4 prerequisites](../../../runtime/docs/tests.md#character-and-rig-motion). The optional native image comparison needs Metal. No spatial SDK is required. Run from the repository root with a new output directory.

```sh
(cd ncf && cargo build --locked --release -p ncf-preview)
(cd runtime && cargo build --locked --release -p nothing-engine --no-default-features --features skia-gpu --example rig_cases --example rig_frame)
cd ncf
study=rfcs/parameter-grids
out=target/grid-review
python3 -B "$study/handoff.py" "$out"
python3 -B "$study/numeric.py" "$out/numeric"
python3 -B "$study/diagnostics.py" "$out/diagnostics"
python3 -B "$study/pictures.py" "$out" --native
python3 -B "$study/review.py" "$out"
```

For a CPU run, build just `rig_cases` without `--features skia-gpu` and omit `--native`. Open `review.html` in the output folder. The full scenes, per-edit diffs, input addresses, calculated errors and reader diagnostics are beside the review. The `art` symlink points to the original Arcade files. Keep the study outputs local. To inspect the editor's source-only operation separately, run the following from `ncf/` after the study.

```sh
python3 -B "$study/reopen.py" "$out/arcade/sdk-hand.nothing" turn \
  --move 0.25 0.3333333333333333 --out "$out/arcade/reopened.nothing"
cmp "$out/arcade/reopened.nothing" "$out/arcade/sdk-moved.nothing"
```

To check the original take, render both scenes at their authored resolution with the same preview binary.

```sh
mkdir "$out/original" "$out/flat"
target/release/ncf-preview rfcs/rig-primitives/arcade.nothing --frames 0..95 --png -o "$out/original/{frame:03}.png"
target/release/ncf-preview "$out/arcade/sdk-base.nothing" --set pitch=0 --frames 0..95 --png -o "$out/flat/{frame:03}.png"
diff -qr "$out/original" "$out/flat"
```
