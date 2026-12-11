# The author trial

Six authors each read one page and nothing else. The page was the same for all six except its brush section, which taught one of the three [candidate spellings](../candidates.md). For each spelling one author ran on a small language model and one on a mid-size one. None could use tools, read files or ask questions. [Answer sheets](sheets.md) · [Results](../README.md#the-author-trial)

The page below is the one for spelling B, as sent. It teaches the base format in six paragraphs, then brushes, then sets two briefs and four reading questions. The artwork files it names were never shown to the authors.

````markdown
You are an author trial for a scene file format called .nothing (NCF). Answer ONLY from the guide below. Do not use any tools, do not read or search any files, and do not ask questions. Your whole reply is the answer sheet described at the end.

# Guide

Write UTF-8 XML with one `scene` root. For a fixed canvas, give it a positive `width` and `height`. Set `background="#RRGGBBAA"` on the scene for a solid canvas. A timed scene declares `frame-rate`, such as `24`. Scene children draw over the background in source order. Coordinates increase rightward and downward.

A shape owns one geometry, an optional fill, and any number of strokes.

```xml
<scene width="64" height="48">
  <shape translate-x="32" translate-y="24">
    <rect width="48" height="32"/>
    <fill><paint><solid color="#3366FFFF"/></paint></fill>
  </shape>
</scene>
```

Geometry: a `line` takes endpoints in `x1 y1 x2 y2`. A `polyline` takes coordinate pairs in `points`. For a `path`, put the raw SVG path command string in `d`, for example `<path d="M8 8 C20 0 40 40 60 8"/>`.

Paint: draw the fill first, then sibling strokes from bottom to top (the first stroke in the source is the lowest). Each stroke follows the same contour and owns its explicit `stroke-width`. Caps (`stroke-linecap`) are butt, round, or square. Joins (`stroke-linejoin`) are miter, round, or bevel. A fill or stroke owns one or more `paint` children. Each paint contains one `solid` with `color="#RRGGBBAA"` (eight hex digits, always with the alpha byte).

For a road, put a 12-unit dark stroke and an 8-unit light stroke on one polyline, in that order. They share the bend.

To reveal a stroke, put `<trim start="0" end="1"/>` inside that stroke and animate its `end`. Both endpoints use the contour's local arc length as one unit, in [0, 1] on an open contour. Equal or crossed endpoints give empty coverage.

```xml
<scene frame-rate="24" width="128" height="96">
  <shape translate-x="16" translate-y="16">
    <polyline points="0,0 60,0 60,40"/>
    <stroke stroke-width="12">
      <paint><solid color="#27272AFF"/></paint>
    </stroke>
    <stroke stroke-width="8" stroke-linecap="butt">
      <trim start="0" end="0">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0" ease="linear"/>
          <key frame="24" value="1"/>
        </animate>
      </trim>
      <paint><solid color="#F4F4F5FF"/></paint>
    </stroke>
  </shape>
</scene>
```

Keys: put `animate` directly inside the element that owns the property. Its `attributeName` names that property. Give each track at least two keys in increasing time. Each key has a `value` and a `frame`. Give every key except the last an outgoing `ease`: `hold`, `linear`, or `spline` (with `keySplines="x1 y1 x2 y2"`). Supply the base attribute on the owner even when it carries a track. After the last key, `fill="freeze"` on the animation holds the last value.

## Brush strokes

To draw a stroke with artwork, put one `brush` inside the stroke, beside its `trim` and `paint` children.

`<brush type="stretch" href="./strip.svg"/>` fits one copy of the artwork to each piece of contour the stroke keeps. The artwork is an SVG drawn along +x. Its left end lands on the start of the piece and its right end on the end. Its height spans the `stroke-width` and its horizontal midline follows the contour. A trim selects the piece first and the whole artwork is fitted to that piece, so a write-on always ends in the artwork's own tail.

`<brush type="scatter" href="./tip.svg" spacing="12" orient="auto"/>` places copies of the artwork every `spacing` local units along each piece, starting at the start of the piece. Each copy is as tall as the `stroke-width` and centered on the contour. `orient="auto"` turns each copy to face along the contour. The default `none` keeps it upright.

The artwork supplies coverage only. The stroke's paints color it. Caps and joins do not apply to a brushed stroke: the ends of the mark are the ends of the artwork.

# Task

Brief 1. Write a complete scene, 320 by 120 at 24 frames per second, with background #F5F1E8FF. It has one shape with a smooth open path that runs from (30, 80) to (290, 60). On that path:
- a plain stroke 1.5 units wide in #B91C1CFF, visible on every frame, painted underneath;
- above it, a brushed stroke that stretches the artwork `./flourish.svg` along the path, 22 units wide, in ink #1C1917FF. It writes on from nothing at frame 0 to the whole path at frame 18 with linear easing, and stays.

Brief 2. Give the whole scene again after this edit: the brushed stroke now scatters the artwork `./fleck.svg` every 9 units, each copy 14 units tall and turned to follow the path. Nothing else changes.

Questions. Answer each in one short line.
Q1. A shape has `<line x1="0" y1="0" x2="200" y2="0"/>`. Its brushed stroke stretches a strip that is 100 wide and 20 tall, with a notch at x = 40 of the strip, and is trimmed from 0 to 0.5. At what x on the line does the notch land?
Q2. On the same line, a scattering brush has spacing 30 and the stroke is trimmed from 0.25 to 0.65. At which x positions are the copies centered?
Q3. Which attribute, on which element, would you key so the scattered copies spread apart over time?
Q4. The stroke also says `stroke-linecap="round"`. What ends does the brushed mark have?

# Answer sheet

Reply in exactly this form and nothing else:

SCENE 1
```xml
...
```
SCENE 2
```xml
...
```
Q1: ...
Q2: ...
Q3: ...
Q4: ...
GUESSED: one line naming anything the guide did not tell you and you had to guess, or "nothing".
````

## The brush section for spelling A

````markdown
## Brush strokes

Two elements draw a contour with artwork. Each takes the place of a `stroke` in a shape and accepts the same `trim` and `paint` children.

`<art-stroke href="./strip.svg" width="18">` fits one copy of the artwork to each piece of contour it keeps. The artwork is an SVG drawn along +x. Its left end lands on the start of the piece and its right end on the end. Its height spans `width` local units and its horizontal midline follows the contour. A trim selects the piece first and the whole artwork is fitted to that piece, so a write-on always ends in the artwork's own tail.

`<stamp-stroke stroke-width="18" spacing="12" orient="auto"><tip href="./tip.svg"/>...</stamp-stroke>` places copies of the tip every `spacing` local units along each piece, starting at the start of the piece. Each copy is `stroke-width` tall and centered on the contour. `orient="auto"` turns each copy to face along the contour. The default `none` keeps it upright.

The artwork supplies coverage only. The paints color it. Caps and joins do not apply to these elements: the ends of the mark are the ends of the artwork.
````

## The brush section for spelling C

````markdown
## Brush strokes

To draw a stroke with artwork, add brush attributes to the stroke. Its `trim` and `paint` children stay as they are.

`<stroke stroke-width="18" brush-href="./strip.svg" brush-type="stretch">` fits one copy of the artwork to each piece of contour the stroke keeps. The artwork is an SVG drawn along +x. Its left end lands on the start of the piece and its right end on the end. Its height spans the `stroke-width` and its horizontal midline follows the contour. A trim selects the piece first and the whole artwork is fitted to that piece, so a write-on always ends in the artwork's own tail.

`<stroke stroke-width="18" brush-href="./tip.svg" brush-type="scatter" brush-spacing="12" brush-orient="auto">` places copies of the artwork every `brush-spacing` local units along each piece, starting at the start of the piece. Each copy is as tall as the `stroke-width` and centered on the contour. `brush-orient="auto"` turns each copy to face along the contour. The default `none` keeps it upright.

The artwork supplies coverage only. The stroke's paints color it. Caps and joins do not apply to a brushed stroke: the ends of the mark are the ends of the artwork.
````

## What the questions test

| Question | Right answer | Rule it reads |
| --- | --- | --- |
| Q1 | x = 40 | The trim keeps x 0 to 100. The 100-unit strip is fitted to that piece, so the notch at 40 lands at 40. Fitted to the whole line it would land at 80. |
| Q2 | 50, 80 and 110 | The trim keeps x 50 to 130. Copies start at the start of the piece and step by 30. |
| Q3 | The spacing value on its owner | `spacing` on `stamp-stroke`, on `brush`, or `brush-spacing` on `stroke` |
| Q4 | The artwork's own ends | Caps do not apply to a brushed stroke. |
