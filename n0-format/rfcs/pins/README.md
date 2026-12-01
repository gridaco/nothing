# Pins

**Status — Deferred, 2026-12-01.** [Attached drawables](../attached-drawables/README.md) was chosen as the layout primitive instead. Pins are kept as the study of relations between siblings and of sizes taken from a parent, both outside that chapter. Discussion: [gridaco/nothing#147](https://github.com/gridaco/nothing/issues/147).

A design study for the layout model of NCF, the scene format whose first consumer is N4. It builds on the [NCF Level 1 review draft](../../spec/README.md). The deliverables were a specification and the cases that prove it. The resolver here exists to run them and is meant to be thrown away.

| Read | For |
| --- | --- |
| [spec.md](spec.md) | The proposed chapter: boxes, pins, evaluation order, animation, and the alternatives it was chosen over |
| [guide.md](guide.md) | The same model in about 1,000 words, as it would be taught in `llms.txt` |
| [precedents.md](precedents.md) | SVG, CSS anchor positioning, Rive, Unity, Godot, Figma, Qt, Android, Apple, Blender, After Effects, the earlier Grida draft and N4's own `<text-anchor>` |
| [cases/](cases/) | 33 scenes, each with expectations another implementation can read |
| [authors/](authors/) | Scenes written by authors who saw only the guide |

## The proposal

Flex is not the primitive. The primitive is a **pin**: one line of a box placed against one line of its parent or a sibling.

```xml
<shape id="title" right="96" top="80">…</shape>               <!-- 96 inside the right edge -->
<shape left="title" right="title" top="title.bottom 16">     <!-- as wide as the title, 16 below it -->
  <rect height="4"/>
</shape>
```

1. Every `shape`, `group` and `sequence` has a box derived from its content.
2. A pin is an attribute named after the drawable's own line: `left`, `center-x`, `right`, `top`, `center-y`, `bottom`, `baseline`. Its value is `[reference] [gap]`.
3. One pin places a box. Two edge pins make a slot. A drawable with no size of its own takes the slot's size, and any other sits in the middle of it.
4. `parent` is the nearest enclosing box that has a size. A group without a size is never the parent, and a pin on such a group moves the children it carries.
5. Layout runs first and adds one translation in front of the existing transform. It never reads a transform.
6. Keying a pin, a size or the copy moves everything pinned downstream. Keying a transform moves one picture. A key on a pin is itself a pin, so a pinned line can travel from one sibling to another.
7. Every document has one result. A pin that cannot be evaluated is ignored and reported.

The source stores causes and never results. A position is a coordinate or a pin, and a size is stated or taken from a slot. Nothing resolved is written back, which is where this parts from Figma's `x`, `y`, `width`, `height` plus a constraint.

## What ran

```sh
python3 n0-format/rfcs/pins/engine/check.py            # 33 cases, twice: arithmetic text metrics and PT Serif
python3 n0-format/rfcs/pins/engine/check.py --render   # the same, with a WebP picture of every sample in out/
python3 n0-format/rfcs/pins/engine/check.py --dir=n0-format/rfcs/pins/authors
python3 n0-format/rfcs/pins/engine/fuzz.py 5000
python3 n0-format/rfcs/pins/engine/flex.py 5000
python3 n0-format/rfcs/pins/engine/check.py --render --out=n0-format/rfcs/pins/pictures plate numeral component lower-third
```

These need Python 3.9, Pillow and fontTools. The real-font run and the pictures read PT Serif from the repository's shared font corpus, or from `NCF_FONTS`. Without it the arithmetic run still passes.

A picture draws each box over the scene. A blue box is pinned on at least one axis, a gray box is free and a dashed box is a group. An orange quad is a box after its transform, and a red segment runs from a pin's reference line to the line it pins. The pictures land in `out/`, which is not committed. Four cases are kept in [pictures/](pictures/), written by the last command above.

![A plate that grows with the word it holds](pictures/09-plate@frame-12.webp)
![A dot and a minor version pinned after a numeral that changes](pictures/19-n4-numeral@frame-24.webp)
![One component placed in slots of three sizes](pictures/22-component@time-3-2s.webp)
![A lower third whose name and role are pinned inside it](pictures/24-lower-third@frame-30.webp)

| Check | Result on December 1, 2026 |
| --- | --- |
| Cases | 33 of 33 pass under both measurers |
| Authors' scenes | 9 of 9 pass |
| Randomized documents | 5,000 documents sampled at Base and two frames: 133,362 pins applied, 246,599 diagnostics, 1,683 samples with a cycle. Eight properties held in every one. |
| Flex lowering | 5,000 random containers agree with their pins |

The eight properties: nothing raises and every box is finite; resolving twice gives the same boxes; no transform moves a box; reordering siblings moves no box; every pin that was kept holds exactly; a subtree resolves the same boxes under a frame of equal size or under a plain group; a pinned group shifts what it carries by one offset and leaves in place what is pinned to the parent alone; and a pin that names nothing, added to a plain group, moves no drawable inside it. Most generated documents are wrong on purpose. Three deliberate bugs were each caught: `translate` leaking into layout, a rule that treats the first sibling differently, and a pinned group that drags the children pinned to the parent.

| The brief asked for | Case |
| --- | --- |
| Text on the right, aligned right | [02](cases/02-right-aligned-text.nothing) |
| Connect one thing to the next | [06](cases/06-chain-baseline.nothing), [09](cases/09-plate.nothing), [19](cases/19-n4-numeral.nothing) |
| Gaps from anchors on x, a free and staggered y | [07](cases/07-stagger.nothing) |
| Working with the transform model | [14](cases/14-transform-after-layout.nothing), [26](cases/26-follow-or-stay.nothing) |
| A model that does not break | [17](cases/17-totality.nothing), [28](cases/28-pinned-group-and-parent-pins.nothing), [32](cases/32-totality-values.nothing), [fuzz.py](engine/fuzz.py) |
| Animability | [08](cases/08-reflow.nothing), [10](cases/10-frame.nothing), [23](cases/23-keyed-line.nothing), [24](cases/24-lower-third.nothing), [29](cases/29-key-between-references.nothing) |
| Figma's authoring experience without its duplication | [25](cases/25-figma-constraints.nothing) |
| One source at several sizes | [11](cases/11-responsive-column.nothing), [16](cases/16-percent-lines.nothing), [22](cases/22-component.nothing) |
| Flex later, or one model | [flex.py](engine/flex.py), [spec](spec.md#flex-and-grid) |
| Building on the Level 1 draft | [27](cases/27-moving-card-restated.nothing) |

Case 27 is the draft's own [moving card](../../examples/composition-card.nothing), restated with pins. It reproduces the numbers the draft publishes for that scene: the stripes at x = 100 and 272, the aperture from 176 to 304, the caption centered at 160 on the baseline at 128, and the window's corner at (30.4, 24.4) when the card scales about its middle. The draft's walkthrough ends by widening the canvas to 400 and noting that "the authored windows, caption anchor and pivot keep their coordinates" and that fitting "would require an additional layout rule". The restated file is checked at 400 as well: the right window keeps its margin, and the caption and the pivot follow the middle.

## Learnability

The NCF doctrine asks that a format be tested with an example the guide has never shown. Ten fresh agents, on a small and a mid-sized model, read the Level 1 `llms.txt` and the guide entry, and no other file. Writers worked from a brief without computing any text width. Readers answered six questions about boxes at frame 12, and their answers were compared with the resolver's.

| Guide | Author | Task | Result |
| --- | --- | --- | --- |
| First wording | A, small | Read: a frame from a slot, a keyed gap, a transform, a fixed size in a slot | 6 of 6 |
| | B, mid-sized | The same reading | 6 of 6 |
| | A | Write: a headline, a plate that fits a word, a rule as wide as the headline | Resolves as briefed |
| | B | Write: a footer bar between margins, three aligned items, fading and rising in | Resolves as briefed |
| | C, mid-sized | Write: three chained words, a staggered rise, a copy change that reflows, a rule under the row | Every pin written on `text` and `rect` instead of the shape |
| Says where a pin is written | D, small | The same brief as C | Resolves as briefed |
| | E, small | Write: a scene with no canvas size, with a HUD in a fading group, a keyed progress bar, a wrapping caption, a half-width card | Resolves as briefed at three viewports |
| Final rules | F, small | Read: a pinned group with one child pinned to the parent, a key between two lines | 3 of 6. Counted the parent-pinned child in the group's box, which the guide did not rule out. |
| | H, mid-sized | The same reading | 3 of 6, for the same reason |
| | F | The same brief as C | Resolves as briefed |
| | G, small | Write: three tabs, an underline that slides from tab to tab and takes each width, a card, a chip on a sentence's baseline | Resolves as briefed |
| | H | The same brief as G | Resolves as briefed |
| Final rules, with that sentence added | I, small | The same reading as F | 6 of 6 |
| | J, mid-sized | The same reading | 6 of 6 |

Seven of eight scenes were valid as written, and the readers were right on 30 of 36 answers. Both shortfalls traced to one missing sentence each, and each was confirmed fixed by authors who had not seen the earlier wording. Author C's mistake is the one finding about the design and not the wording. In NCF a position lives on the geometry today (`rect x`, `text y`), so a pin beside it is a natural guess. The spec keeps pins on the drawable because a shape keeps its place when its geometry is replaced, and a reader reports the misplaced attribute at its source. C's scene with its pins moved to the shapes was valid under the first rules. Under the final rules its first word is pinned to the canvas by `left="0"`, which that author had been taught meant the group's origin, and the resolver reports that the row's pin moves nothing.

## Review

After the first report an independent reviewer was given the spec, the guide and the resolver and asked to break them. It reproduced ten findings by running code.

| Finding | What changed |
| --- | --- |
| Pinning a plain group collapsed its children. One pin on a fading HUD sent its safe line to the origin, and a component placed by one pin wrapped its text at zero width. | The rule for `parent`. It was the CSS rule: a pinned group is the containing block, a zero box at its origin when it has no size. Now a group without a size is never the parent, and its pin moves only the children it carries. |
| A key could change a gap or a line and nothing else, so a highlight could not move from one tab to the next. | A key on a pin is a pin, and two keys blend two positions. |
| A group's baseline was its bottom edge, so a chip could not sit on a sentence's baseline. | A group offers the highest first baseline of the text inside it. |
| A spline-eased key read the wrong line on its own frame. A key naming a line on a baseline pin was overridden. A mask on a placement of another scene was dropped. | Resolver faults, fixed. |
| Nine inputs raised or produced a number that was not finite, among them a key of `50%`, `width="auto"`, a gap of `1e999` and a scene that places itself. | Each now has a row in the spec's table and a defined result. The randomized check generates them. |
| An ignored pin decided what kind of group its owner was. | What a group is, and which pins place an axis, are read from the attributes that are written. |
| An empty group pulled its parent's box to the origin. | A drawable with nothing to measure has no box. |
| A plate and a label pinned to each other's edges are a cycle, though line by line they are not. | Not changed. Recorded as [open question 9](spec.md#open-questions). |

It also listed what pins cannot say: connectors between two drawables, a plate that fits the widest line of wrapped text, and tables. Those are in the spec's open questions.

## Decisions a reviewer could take the other way

These are the calls the proposal makes that a reviewer could reasonably make the other way. Each has its alternative in the [spec](spec.md#design-evidence).

1. **Layout never reads a transform.** This is the rule everything else leans on, and it has a cost in existing files: a shape positioned by `translate-x` has its box at the place it was moved from. Static placement that others attach to is written with coordinates or pins.
2. **One primitive in Level 1.** No flex and no grid. Pins reproduce a row or column with gap, padding, start, center, end and baseline alignment. They cannot divide free space or wrap. The seam for a later container is one sentence.
3. **A group without a size is never the parent.** Its children pin to the canvas or to the next group out that has a size, and a pin on the group moves only the children it carries. The alternative is the CSS rule, where a pinned group becomes the reference for its children. It reads naturally for `top="0"` and collapses everything else, which is what the review found.
4. **CSS edge names on the drawable, value `[reference] [gap]`.** Not `u` and `v`, though the idea behind them is kept: a distance from the far edge replaces a coordinate and never sits beside it.
5. **A fixed-size drawable in a slot is centered.** CSS would keep its start edge.
6. **What else Level 1 gains.** `id`. `width` and `height` on `group` and `sequence`. Geometry coordinates that default to 0. A `rect` or `ellipse` size that may be omitted in a slot. A pivot as a share of the box.

## N4 as a consumer

- `<text-anchor target="Major" point="last-line-right-baseline"/>` becomes `left="major.right 34" baseline="major"`, and the target may animate. [Case 19](cases/19-n4-numeral.nothing) restates the kinetic headline. A multi-line target needs the last line's end as a line, which is an [open question](spec.md#open-questions).
- RFC 0012's pivot as a share of the box is the percentage pivot here, and its note that "centring a text needs an alignment property of its own" is a center pin.
- A composition with no size takes the slot of each placement. [Case 22](cases/22-component.nothing) places one scene at three sizes.
- The integration surface is small. After sampling and before transforms, the resolver returns one offset per drawable and the sizes it derived. The engine adds the offset to the translation and uses the sizes where the source omitted them.
- Layout runs per sample. Text measurement is the cost, and it caches on copy, face, size and wrap width.
- A drag on a pinned axis edits one gap. The host can move the picture at once, since the gap changes by the pointer's distance, but it needs to know which other drawables follow. The resolver should return that set.
- N4 rounds an anchored position to whole pixels. Layout here does not round. Snapping stays a host choice, as RFC 0012 says of a drag.

## Next

The proposal is deferred in favour of [attached drawables](../attached-drawables/README.md), which places a drawable on its host and never on a sibling. If sibling relations are taken up again, the next step is this resolver in Rust inside `ncf-preview`, run against these files.

## Files

| Path | What it holds |
| --- | --- |
| [engine/ncf_layout.py](engine/ncf_layout.py) | Sampling, the pin grammar, the resolver and the transform |
| [engine/measure.py](engine/measure.py) | An arithmetic text measurer for exact expectations, and a real face |
| [engine/check.py](engine/check.py) | The case runner and the expectation format |
| [engine/render.py](engine/render.py) | Review pictures with boxes, pins and painted bounds drawn over the scene |
| [pictures/](pictures/) | Four cases drawn with their boxes and pins |
| [engine/fuzz.py](engine/fuzz.py), [engine/flex.py](engine/flex.py) | The randomized checks |
