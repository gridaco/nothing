# Editable text and choreography

Level 1 admits a title with a literal prefix and an editable animated span.
The designer can change its copy, font metrics or fill while keeping its
identity across a line break. This study records how production tools
approach the further case of staggering generated letters, words or lines.
[Editable text specification](../spec/text.md) · [Font resolution](../spec/fonts.md) · [Property animation](../spec/animation.md)

## What the existing tools let an artist do

The [production survey](text-animation-precedents.md) follows these models through lower thirds, editable title templates, runtime copy and timed subtitles.

| Tool | Relevant behavior |
| --- | --- |
| SVG | A `text` can contain character data and `tspan` elements with local styling and positioning. Position lists address characters, while shaping can combine several characters into one glyph. Whitespace processing and markup boundaries can affect the result. [SVG 2 text](https://www.w3.org/TR/SVG2/text.html) |
| After Effects | Hold keys on Source Text can replace the copy. A text animator can independently vary a property such as position or opacity across a range. The range can count characters, characters excluding spaces, words, or lines. Animating its offset sweeps the selection through the text. [Text animators and selectors](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html) |
| Blender | The String to Curves node takes an editable string and emits positioned character instances. Its line index and pivot outputs let downstream operations act on the layout. Repeated characters can share their curve geometry. [String to Curves](https://docs.blender.org/manual/en/3.3/modeling/geometry_nodes/text/string_to_curves.html) |
| Apple Motion | Sequence Text can distribute a parameter change by character, word, line, or across the whole object. Its two character modes let the author decide whether spaces consume a step. [Sequence Text controls](https://support.apple.com/en-mide/guide/motion/motn1607df2b/mac) |

## The authoring model in Level 1

A shape owns a `text` geometry and its usual paint. The text owns the
baseline origin and an ordered flow of literal copy and `span` children.
The spelling `span` describes an authored range. SVG's `tspan` can also position
individual characters with lists of coordinates, which introduces additional
behavior for an importer to account for. [SVG text positioning](https://www.w3.org/TR/SVG2/text.html)

```xml
<text x="24" y="80" font-family="PT Serif" font-size="48">Regular <span font-weight="700">bold</span> regular again.</text>
```

An editor changing the trailing words patches their original character-data
range. A leaf span can carry a held string track. A fill on a span can carry
the same paint animation as a shape fill. Changing the typeface or width may
move the bold word to another line and preserve that paint track. The
specification includes a complete 24 fps title and expected samples for this
case. [Two-beat title](../spec/text.md#a-two-beat-title)

## Proposed inline objects

A paragraph could contain literal text, spans, and inline objects. Shape
adjacent compatible text runs together. At an inline object, reserve one
indivisible box and retain its source identity. The child gets a local
coordinate system at the box origin and uses its own geometry and paint.
SVG defines a narrower content model for `text`. DirectWrite provides a
precedent for measuring and placing an application-owned graphic within a
line. [SVG text](https://www.w3.org/TR/SVG2/text.html#TextElement) · [DirectWrite inline objects](https://learn.microsoft.com/en-us/windows/win32/directwrite/how-to-add-inline-objects-to-a-text-layout)

```xml
<text x="24" y="80">Press <inline-object width="24" height="24" baseline="18">
    <shape>
      <rect offset-x="0" offset-y="0" width="24" height="24"/>
      <fill><paint><solid color="#3366FFFF"/></paint></fill>
    </shape>
  </inline-object> to continue</text>
```

In this horizontal example the box contributes 24 units of advance, 18
above the baseline and 6 below. It can move as a whole to the next line at
a permitted break. Keying the box width can reflow the following words.
Keying the child's paint or translation preserves the reserved space.
Clicking the rectangle should resolve to the child for a paint edit and to
the wrapper for a spacing edit.

In the proposed selector model, grapheme and word selectors address text.
A line transform includes every item placed on that line. Resolve animated
box metrics before computing lines, then apply line choreography to the
placed items. Specify bidi ordering, break opportunities, vertical metrics,
and caret boundaries before admitting inline objects. The current engine
contract requires an explicit extension to its layout inputs and resolved
artifact for inline objects. [Text-layout scope](../../docs/wg/feat-paragraph/text-layout.md#non-goals)

## Future layout on a path

The text object owns one baseline. A single continuous path can run straight,
bend, and run straight again. With the start offset and start alignment fixed,
inserting a word before the bend moves later letters along the same path.
The bend stays where the artist drew it. Spans retain their local style and
animation as their text moves through the bend.

Keep the copy, span boundaries, baseline geometry, and distance along the path editable.
At a sample time, shape the text and use its advances to place the resulting
typographic units by distance along the sampled curve. Preserve their source
mappings through placement so a click on a rotated glyph still finds its
authored span. Changing a path control point edits geometry. Sliding the
same text along the same curve edits an offset. Both can use property tracks.

SVG permits a designated substring to follow a path. On an open path,
following text without an explicit position resumes at the path endpoint.
Record this as an SVG interchange case. Revisit native inline path switching
if a production example requires a curve to stay attached to a particular
substring as the surrounding copy changes.
Before choosing syntax, also test absolute versus percentage offsets on
a changing path, open-end overflow, closure, bidirectional text, and how an
inline object's baseline and orientation follow the curve. [SVG text on a path](https://www.w3.org/TR/SVG2/text.html#TextOnAPath) · [Existing engine research](../../docs/wg/research/chromium/svg/text-on-path.md)

After Effects exposes a mask path and margins on the text layer. Motion
exposes Path Offset in the text layout inspector. Both support keyframing
the placement of editable text along a path. [After Effects Path Options](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html) · [Motion path animation](https://support.apple.com/guide/motion/animate-text-on-a-path-motn159c36b9/mac)

## Proposed scope for text animation

A dedicated text animation can select units derived from its owning text
or span. Given the resolved copy and layout at time `t`, enumerate the chosen
graphemes, words, or laid-out lines. Each unit retains its source range.
For a first model, give each unit `i` a weight `w(i, t)` in [0, 1].
For a scalar with base value `b` and target `v`, sample
`b + w(i, t) × (v - b)`. Other types need their own interpolation rule.
Ordinary keys and easing can drive the selector. The function describes
observable behavior and requires no authored expressions.

For example, let `p(t)` be an animated boundary measured in units.
With zero-based indices, `w(i, t) = clamp(p(t) - i, 0, 1)` gives a
transition one unit wide. At `p = 1.5` the first unit has full weight,
the second half weight, and the third zero. A spatial matte instead samples
coverage at each painted point and can cut through the middle of a glyph.
The same text can use both operations. Changing the space a span occupies
is a separate layout edit. [After Effects text selectors](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html) · [Track mattes](https://helpx.adobe.com/after-effects/using/track-mattes-and-traveling-mattes.html)

## Choreography as a design test

Suppose the artist also wants the letters to appear four frames apart.
The following samples describe the desired result for that additional edit.
How the document addresses derived units and expresses their timing is open.

1. Use the enclosing composition's local time to resolve the string, font,
   and other properties that affect layout. String segments use `hold`.
2. Lay out the resulting text with its span styles and a known font
   environment. Retain the mapping from source ranges to shaped clusters.
   An invisible unit still occupies its place in the line.
3. For this example, enumerate extended grapheme clusters in logical text
   order within the animated span, starting at zero and counting spaces.
   In this test, unit `i` starts at frame `4 × i` and fades linearly from
   opacity 0 to 1 over four frames. Opacity is 0 before that interval and
   1 afterward. A copy change recomputes the units
   at the same composition time. To replay a reveal at a cut, author its
   timing at that cut.

| Sample or edit | Expected result |
| --- | --- |
| Frame 2 | The string is `Status GO`. G has opacity 0.5 and O has opacity 0. |
| Frame 6 | G has opacity 1 and O has opacity 0.5. |
| Seek directly to frame 24 | The string is `Status RUN`. All three letters have opacity 1. The timing still follows their order in the current copy. |
| Edit the frame-24 copy to `WAIT` | Patch only the second string key's value. A fresh seek to frame 24 shows all four letters. The base string stays `GO`. |

## Decisions to test before adopting syntax

- **Generality.** Try the same timing on three ordered shapes, then change
  the animated property from opacity to translation. Only text needs to
  specify what counts as a grapheme. The timing should have the same meaning
  in all three cases. Keep effect names in the editor's preset vocabulary.

- **Graphemes and shaping.** A decomposed accented letter or an emoji ZWJ
  sequence should enter as one unit. A ligature can span several graphemes.
  Specify how to treat a shaped cluster addressed by different effects or
  crossed by a span boundary. Preserve shaping or diagnose the unsupported
  selection. Test Arabic joining, mixed bidirectional text, and a ligature
  with a known font. [Unicode segmentation](https://www.unicode.org/reports/tr29/) · [Engine text layout](../../docs/wg/feat-paragraph/text-layout.md)
- **Words and lines.** Try the same choreography by word and by laid-out
  line. Specify segmentation, space handling, and logical or visual order.
  Level 1 anchors a marked phrase to its source span. A selector addressing
  whichever words occupy the second laid-out line at sample time expresses a
  different intent and remains open. Narrow the paragraph until the two
  selections differ. A future selector needs to specify the source the editor
  patches when the artist retimes that reflow-dependent selection.
- **Text data and SVG interchange.** Test literal spaces around adjacent
  spans, XML escaping, tabs and newlines, SVG whitespace processing,
  nested styles, and per-character positioning. Test tabs and line breaks
  in both literal copy and string keys serialized as XML attributes.
  Record which SVG cases round-trip and which need
  additional syntax before claiming fidelity.
- **Editor ownership.** A click on the visible O can mean edit its copy,
  move its span, or retime its reveal. Each command should resolve to the
  corresponding string, span track, or authored timing. Test through a real editor
  save and reopen with identical words in two spans and unrelated comments.
