# Candidate representations

Five ways to write a brushed stroke were weighed. Three are spellings of one model and were rendered through small adapters in Nothing. Two are different models and change the picture. [Decision record](README.md) · [Brush strokes](../../spec/brush-strokes.md)

| | Where the brush lives | Status |
| --- | --- | --- |
| A | A stroke element for each kind of brush: `art-stroke`, and `stamp-stroke` with a `tip` | Rendered. Not taken. This is the issue's sketch. |
| B | A `brush` child of `stroke` | **Taken.** Level 1 since 2026-12-12, with its names as written. |
| C | `brush-…` attributes of `stroke` | Rendered. Not taken. |
| D | An image paint in stroke coordinates on a plain stroke | Rejected by the format owner. Its picture is the matte reveal. |
| E | A warp on the geometry | Not taken. Recorded only. |

## One scene in three spellings

The scene is the ensō write-on. The route, the trim keys and the paint are the same in each.

**A. An element for each kind.**

```xml
<art-stroke href="./assets/enso-strip.svg" width="120">
  <trim start="0" end="1">
    <animate attributeName="end" fill="freeze">
      <key frame="0" value="0" ease="spline" keySplines="0.5 0 0.2 1"/>
      <key frame="40" value="1"/>
    </animate>
  </trim>
  <paint><solid color="#14120FFF"/></paint>
</art-stroke>
```

```xml
<stamp-stroke stroke-width="40" spacing="56" orient="auto">
  <tip href="./assets/chevron.svg"/>
  <paint><solid color="#14120FFF"/></paint>
</stamp-stroke>
```

**B. A child of the stroke.**

```xml
<stroke stroke-width="120">
  <trim start="0" end="1">
    <animate attributeName="end" fill="freeze">
      <key frame="0" value="0" ease="spline" keySplines="0.5 0 0.2 1"/>
      <key frame="40" value="1"/>
    </animate>
  </trim>
  <brush type="stretch" href="./assets/enso-strip.svg"/>
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

```xml
<stroke stroke-width="40">
  <brush type="scatter" href="./assets/chevron.svg" spacing="56" orient="auto"/>
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

**C. Attributes of the stroke.**

```xml
<stroke stroke-width="120" brush-href="./assets/enso-strip.svg" brush-type="stretch">
  <trim start="0" end="1">
    <animate attributeName="end" fill="freeze">
      <key frame="0" value="0" ease="spline" keySplines="0.5 0 0.2 1"/>
      <key frame="40" value="1"/>
    </animate>
  </trim>
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

```xml
<stroke stroke-width="40" brush-href="./assets/chevron.svg" brush-type="scatter" brush-spacing="56" brush-orient="auto">
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

## What rendering showed

The three spellings are one model, so they draw one picture. That was checked and it held. `tools/respell.py` writes the scene and ten edits of it in each spelling, 33 scene files in all. Nothing rendered each at frames 12, 24 and 40, and the retimed scene at 12 and 24. All 64 pairs of frames against spelling B are identical byte for byte. The comparison ran with the first adapters during the study, and again with the ratified reader and the adapters in [the archived trial patch](#running-the-comparison-again).

![Eleven scenes at frame 24: the write-on and ten edits of it](pictures/edits.webp)

Left to right from the top: the scene as written, finished sooner, sent along another route, a quarter wider, width keyed from half to full, other artwork, the brush taken off, a tip scattered in place of the strip, a plain line added on the same route, a second brushed stroke in another color, and other ink.

Since the pictures agree, the choice rests on the source.

## What each edit costs

The tool counts the source tokens an edit touches. A token is one element or one attribute, and a changed value counts once.

| Edit | A | B | C |
| --- | --- | --- | --- |
| Finish the write-on sooner | 1 | 1 | 1 |
| Send the mark along another route | 1 | 1 | 1 |
| Make the mark a quarter wider | 1 | 1 | 1 |
| Key the width from half to full | 10 | 10 | 10 |
| Swap the artwork | 1 | 1 | 1 |
| Take the brush off | 3 | 4 | 3 |
| Scatter a tip in place of the stretched strip | 6 | 5 | 5 |
| Add a plain line on the same guide | 5 | 5 | 5 |
| Add a second brushed stroke in another color | 20 | 22 | 21 |
| Change the ink | 1 | 1 | 1 |
| Total | 49 | 51 | 49 |

Seven of the ten edits cost the same everywhere, because they touch the route, the trim, the width or the paint, which every spelling leaves where the stroke already had them. The spread on the rest is one or two tokens. The count does not separate the candidates.

## What does separate them

| Question | A | B | C |
| --- | --- | --- | --- |
| What is a stroke? | Three elements. Every rule that says "stroke" names all three. | One element | One element |
| What changes when a brush is added or removed? | The element's name. Keys on `width` are retargeted to `stroke-width`. | One child element | Two to four attributes |
| Can a key switch between stretch and scatter? | No. An element name cannot be keyed. | Yes, a held key on `type` | Yes, a held key on `brush-type` |
| Where do brush tracks live? | On the stroke element | On the `brush`, beside the values they key | On the stroke, with prefixed target names |
| What does a reader without brushes do? | Reports an unknown element | Reports an unknown element | Draws a plain band and reports nothing |
| Which values must appear together? | The validator needs one `tip` on a `stamp-stroke` | `spacing` where the type samples to scatter | `brush-href` with `brush-type`, and `brush-spacing` with scatter |
| What happens to caps and joins? | They do not exist on the brush elements | They stay authored and have no effect | They stay authored and have no effect |
| Where does the next option go? | On each of the elements that needs it | On `brush` | Another prefixed attribute on `stroke` |

Three of these rows carry the decision. The first two were observed in the reader.

**A reader names `stroke` in five places.** Nothing draws strokes, picks them under the pointer, grows bounds and chooses a single-draw shortcut by that name. The first adapter for spelling A missed the shortcut. Spelling A then went through a different compositing path and came out one level in 255 away from B until every place learned the two new names. A format rule has the same exposure: the stroke order, trim, bounds and attachment rules would each have to say which of three elements they mean.

**Attributes outside the vocabulary are host metadata.** The [Level 1 contract](../../spec/README.md#source-and-names) lets any element carry them and gives them no effect. A reader without brushes therefore accepts spelling C and draws the stroke plain. Both ratified readers were given the C scene and did exactly that, with no report: the picture is the scene's picture with the brush attributes deleted, byte for byte. Both refuse the A scene at `art-stroke`. A missing feature should be reported, and an element is how this format gets a report.

![The brushed mark at frame 12, and the same scene in spelling C read by a reader without the flat attributes](pictures/flat-unread.webp)

**A brush is a group of coupled values with tracks of its own.** `type`, `href`, `spacing` and `orient` only mean something together. The format already writes such a group as a child element of the stroke: `trim`. A stroke that gains or loses a `brush` keeps its identity, its trim, its paints and its keys, and its caps and joins take effect again when the brush goes.

B costs two tokens more than either of the others over the ten edits. Against C the difference is the `brush` element itself, counted once when a brushed stroke is added and once when the brush is removed.

## Two models that change the picture

**D. An image paint in stroke coordinates.** The artwork would be a paint whose coordinates run along the contour and across the stroke. The stroke stays plain, so a trim cuts its band and the paint shows through whatever is left. The issue's draft described this behavior: fit the strip to the whole route and reveal an interval without refitting. The format owner rejected it in review, since a mark cut flat across its width is a matte and not a brush stroke. [How the draft changed](README.md#how-the-draft-changed) The picture is the one [enso-matte.nothing](enso-matte.nothing) draws with a mask today. Against the brushed scene its overlap over union is 0.52 at frame 8, 0.71 at 16, 0.84 at 24, 0.96 at 32 and 0.997 at the end.

**E. A warp on the geometry.** The artwork would be the shape's geometry, bent along a guide by a modifier. Inkscape's Pattern Along Path works this way. The guide then stops being the shape's geometry. A sibling stroke cannot follow it as a plain line, an attachment cannot ride it, and a trim has nothing to measure, because a fill has no trim. Shape-wide modifiers are also a [deferred proposal](../geometry-modifiers.md) with unsettled ordering rules. A brush on one stroke needs none of that.

## Running the comparison again

The patch and reader are pinned together at the study revision. Use a
detached worktree with the native dependencies of that revision. Run
these commands from the repository root. The last step reverses the patch
in the study worktree.

```sh
study=$(mktemp -d)
git worktree add --detach "$study/source" 33ced22a160084243be3616e0ab55d0282981ef1
cd "$study/source"
work=$(dirname "$(dirname "$(git ls-files '*/engine/Cargo.toml')")")
trial=ncf/rfcs/artistic-strokes
git apply --check "$trial/tools/trial-spellings.patch"
git apply "$trial/tools/trial-spellings.patch"
(cd "$work" && just host-native)
python3 -I "$trial/tools/respell.py" edits "$trial/enso-brush.nothing" --out "$study/spellings"
cp -R "$trial/assets" "$study/spellings/assets"
cli=$(sed -n 's/^default-run = "\(.*\)"/\1/p' "$work/engine/Cargo.toml")
"$work/target/debug/$cli" render "$study/spellings/scatter.A.nothing" --frames 12,24,40 --out "$study/out-scatter-A"
git apply -R "$trial/tools/trial-spellings.patch"
```

The patch adds the study rows as a second vocabulary table inside Nothing, so the ratified inventory is not touched. It teaches the reader spellings A and C and changes nothing about how a brush is drawn. It was cut against the reader as ratified and may need refreshing after later changes to those files. `respell.py spell <scene> A` prints one scene in a chosen spelling.
