# Geometry modifiers and branches

**Deferred proposals.** The accepted decision (A) is that one shape can own
several sibling strokes. Each follows the same contour and owns its stroke
width and paint stack. A road can therefore have a wide casing and a narrow
center stripe. Moving a bend edits one vertex. The two proposals below explore
shape-wide or branched processing of that geometry. Level 1 addresses a
narrower operation with `trim` on the stroke that owns a reveal. B and C
below deliberately use different owners to test further design choices.
Their XML is proposal material. A `brush` follows the same choice as `trim`: it belongs to the one stroke it changes, and a warp on the geometry was weighed and not taken. [Working paint specification](../spec/graphics.md#paint) · [Stroke trimming](../spec/contour-trim.md) · [Brush candidates](artistic-strokes/candidates.md#two-models-that-change-the-picture)

## B. Shape-wide modifiers

Place modifiers inside the geometry element and apply them in document order.
Every stroke receives the resulting contour. In this sketch the artist keys
one end position, expressed as a fraction of the route's length.

```xml
<shape>
  <polyline points="0,40 40,0 80,40">
    <trim start="0" end="1">
      <animate attributeName="end" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="24" value="1"/>
      </animate>
    </trim>
  </polyline>
  <stroke stroke-width="12"><paint><solid color="#27272AFF"/></paint></stroke>
  <stroke stroke-width="8"><paint><solid color="#F4F4F5FF"/></paint></stroke>
</shape>
```

At frame 12 both strokes reach halfway. If the casing needs to be visible
throughout, B requires a separate shape for the full route. A subsequent
bend edit must reach both copies. With several modifiers, order also matters:
rounding corners before trimming measures progress along the rounded route.
[Lottie shape modifiers](https://lottie.github.io/lottie-spec/latest/specs/shapes/)

## C. Explicit geometry branches

Allow a derived shape to take its parent's evaluated contour as input. Local
modifiers affect the strokes inside that branch. Here the artist sees the
whole casing at frame 0 and half the center stripe at frame 12.

```xml
<shape>
  <polyline points="0,40 40,0 80,40"/>
  <stroke stroke-width="12"><paint><solid color="#27272AFF"/></paint></stroke>
  <derived-shape>
    <trim start="0" end="1">
      <animate attributeName="end" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="24" value="1"/>
      </animate>
    </trim>
    <stroke stroke-width="8"><paint><solid color="#F4F4F5FF"/></paint></stroke>
  </derived-shape>
</shape>
```

The route and its keyable bend still have one source location. To understand
a selected stripe, an author must trace its input to the parent. Adoption
would require rules for branch drawing order, coordinates, masks, and opacity.
Using the expanded boundary of a stroke as branch input is a separate question.

## Case for a future review

Keep the road visible while a short highlight travels along it. Give the
highlight a wide translucent stroke and a narrow bright stroke. Change the
bend, then change the highlight's timing. Compare the source patches under
B and C and with a trim local to each highlight stroke. This tests whether
an independently editable branch earns its scope when two strokes need the
same moving segment.
