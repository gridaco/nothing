# Redrawing one look

Can an artist lift one cheek when [Arcade](../README.md) looks up and
right, leave the other eight poses alone and still blink while speaking?
[Cubism](https://docs.live2d.com/en/cubism-editor-manual/keyform-xydirection/)
supports editing the four diagonal forms.
[Harmony](https://docs.toonboom.com/help/harmony-20/premium/master-controller/about-grid-wizard.html)
interpolates a grid of poses made with the same drawings.

**Finding.** One [product](../../../spec/correctives.md#the-combine-element)
per pose makes the edit local with Level 1 syntax. The extra cost is in
setting up the controls. For this face, keep the recipe and defer new
grid syntax.

## Repeat the edit

Use Python 3.9 or newer. After [preview setup](../../../tools/ncf-preview/README.md#first-build),
run from `ncf/`. The [study](study.py) writes editable scenes to a fresh
directory with copies of Arcade's textures. Omit both options to generate
only the scenes and expected results. Add the optional native flag after
building [rig_cases](../../../../runtime/docs/tests.md#character-and-rig-motion).

```sh
cargo build --locked --release -p ncf-preview
out=$(mktemp -d)
python3 -B rfcs/rig-primitives/portrait/study.py "$out" \
  --preview target/release/ncf-preview
diff -u "$out/portrait.nothing" "$out/diagonal.nothing"
```

The optional flag is `--native ../runtime/target/debug/examples/rig_cases`.
Use a new output directory for each run. A difference from `diff` is expected.

In a copy of `portrait.nothing`, find the face warp's `right-up` target.
Change pair 42 from `542.27,437.82` to `550.27,429.82`. This is the entire
edit in `diagonal.nothing`. No keys change. In `compare-16.png` the
original is on the left and the edit on the right. In `compare-72.png`
the eyes close while the mouth opens. The same point moves by
(+2, −2) at frame 88 where both controls are 0.5. The other eight authored
directions at 0, 8, 24, 32, 40, 48, 56 and 64 keep their original images.

In a second copy, edit pair 42 of `center-level` from `522,456` to
`530,448`. This gives `neutral.nothing`. The edit still contributes one
quarter at frame 88. For a change confined to a blinking diagonal,
`closed.nothing` lifts a point below the eye by eight pixels with
`right × up × blink`. It affects 70, 72 and 74 of the sampled frames.

## What the artist edits

Both [encodings](forms.py) start with the same nine drawings of a
63-point face lattice. The vertical turn bends the facial features inside
the rim. Arcade's hair, tilt, clipping, mouth selection and jaw tracks
retain their own controls. The table counts the entire face warp including
its basis and the two drives shared with the original rig.

| Encoding | Drives | Products | Point pairs | Diagonal edits | Neutral edits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Axes and corrections (`offset-` files) | 4 | 4 | 567 | 1 | 5 |
| Product per pose | 6 | 9 | 630 | 1 | 1 |
| Direct table of nine drawings, hypothetical | 0 | 0 | 567 | 1 | 1 |

The first recipe adds the horizontal and vertical offsets. For basis B,
horizontal H, vertical V and intended corner C, the stored corner target
is C − H − V + 2B. Revising B requires updating all four corners to keep
them in place.

The second recipe gives each axis three piecewise linear weights. At
turn 0.25 the left, center and right weights are 0, 0.75 and 0.25.
Multiply each by the three pitch weights. The nine products sum to one,
so the [offset sum](../../../spec/shape-keys.md#evaluating) cancels the
basis. Each target holds an actual drawing. Even the neutral drawing has
an explicit target in this trial. A direct table with its neutral drawing
as basis would save the extra list and helpers. That representation has
no reader in this study.

## Smile through speech

The named `grin` parameter raises the brows and bends the mouth corners
on all three drawings. It rises from zero at 56 to 0.6 at 68, holds
through 72, falls to 0.2 at 74 and releases at 76. The blink closes at
71–72. Only the selected mouth paints. At 76 the preview matches the same
frame with `--set grin=0`. Supplying the five grin keys as a host track
also reproduces the sampled images.

In `quiet.nothing`, a [combined weight](../../../spec/correctives.md)
reduces jaw movement by a quarter at full grin. Jaw opening is now
`jaw × (1 − 0.25 × grin)`. At frames 68 and 72 the preview matches
separate host replacements of 0.85 and 0.6715 on the original scene.
This tests a saved expression on artwork. A preset that rewrites existing
parameters, as in [Cubism](https://docs.live2d.com/en/cubism-sdk-manual/expression/),
would also affect other consumers and could clamp at the parameter bounds.
That distinction remains open for rigs with shared controls.

## What ran

A six-pixel red square on a single warp checks the two recipes independently
of the portrait. The [marker](../../../conformance/painted-meshes/half.png)
uses the opaque half of an existing test texture. Interpolate its authored
displacements first across rows, then between rows and finally between
open and closed eyes. An eight-pixel edit to the open upper-right corner
adds `8 × max(turn, 0) × max(pitch, 0) × (1 − blink)` pixels.
Four probes per sample bracket both edges.

For each recipe the 3 × 3 grid has 25 samples and the 3 × 3 × 2 grid
has 75. Repeating both after the edit gives 400 samples in total.
The preview and Nothing headless CPU each passed 1,600 probes. These counts
are separate from format conformance.

The preview compared 17 portrait frames including a return across the
cell interior. The two original encodings rendered identical PNGs there.
Nothing headless CPU compared 594 two-by-two pixel blocks across the face,
mouth and hair at each of frames 0–95 and again at 72. The two encodings
and the host grin agreed with the reference throughout. The diagonal
edit changed frames 9–23 and 69–95, the neutral edit changed 0–7 and
81–95, and the three-way correction changed 69–74. Removing the grin
changed 57–75. The two quieter speech samples also matched the host
replacements. Each comparison uses the same painter on both sides.
These checks leave larger rigs and interactive authoring open.
