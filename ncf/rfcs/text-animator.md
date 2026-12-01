# Choreography over editable text

**Status: deferred RFC.** A designer may want one motion to travel through
a paragraph and survive a change of copy or line width. The Level 1 draft
already lets an author animate an explicitly marked span. This proposal
addresses units derived from text and layout. [Level 1 text](../spec/text.md)

In this candidate syntax, the first visible letter rises over six frames.
The last starts its rise twelve frames after the first. Replacing the word
preserves the arrival time of the last letter.

```xml
<text x="0" y="64">Turn<text-animator unit="grapheme" spread-frames="12" translate-y="24">
  <animate attributeName="translate-y" fill="freeze">
    <key frame="0" value="24" ease="linear"/>
    <key frame="6" value="0"/>
  </animate>
</text-animator></text>
```

A generator can apply the same shared curve to an ordinary paragraph and
export positioned letters with individual tracks. Both workflows permit a
copy edit and a timing edit at their respective sources. A dedicated element
would let a receiving editor recover the paragraph and shared motion from
the NCF document alone.

Adoption needs an editing case that distinguishes a dedicated text operation
from ordinary span animation and a general scheduling operation. Test which
source an editor patches after reflow, and how a selected unit maps to ink
when several graphemes share a glyph. The spelling, unit selection and
scheduling rules remain open. [Text design cases](../docs/text.md) · [Production and SDK precedents](../docs/text-animation-precedents.md)
