# Native-size image placement

**Status — Deferred for further study, 2026-11-30.** The current image paint on a shape with explicit bounds meets the artwork needs reviewed so far. Authors can match those bounds to the asset when placing it at its natural size. [Current image placement](../spec/spatial.md#footage-behind-a-stationary-window)

## Proposal under study

The first child below proposes a new drawable. The second child uses current NCF image paint. Replacing a 100 × 50 asset with a 200 × 100 asset doubles the first picture's extent and leaves the second crop at 64 × 64.

```xml
<scene width="320" height="144">
  <image href="./art.png" translate-x="12" translate-y="16"/>
  <shape translate-x="240" translate-y="16">
    <rect width="64" height="64" anchor-u="0" anchor-v="0"/>
    <fill><paint><image href="./art.png"/></paint></fill>
  </shape>
</scene>
```

| Predecessor | Relevant behavior |
| --- | --- |
| Nothing | The earlier Nothing Signal Atlas study placed bathymetry with a source and a host label. The image supplied its size. Original survey (`39af076a:examples/signal-atlas/survey.xml`) |
| HTML | An ordinary unsized `img` can take its dimensions from its resource. When the author provides a width, the intrinsic ratio can determine the height. [CSS replaced-element sizing](https://www.w3.org/TR/CSS22/visudet.html#inline-replaced-width) |
| SVG 2 | An `image` references raster or SVG artwork by the same `href`. Automatic dimensions use the asset's intrinsic dimensions and aspect ratio. A lone `viewBox` supplies a ratio. [Image placement](https://www.w3.org/TR/SVG2/embedded.html#Placement) · [Intrinsic sizing](https://www.w3.org/TR/SVG2/coords.html#IntrinsicSizing) |

## Questions for further study

- When an author replaces a linked image with a larger one, which real edits call for the placement to grow, and which call for preserving the crop? Compare those edits using the existing shape and the proposed drawable.
- How should an SVG with only a `viewBox`, or with neither dimensions nor an intrinsic ratio, be sized? One candidate uses CSS default object sizing with a 300 × 150 box in scene units. A square ratio alone would yield 150 × 150, and a source with neither size nor ratio would yield 300 × 150. [CSS Images sizing algorithm](https://www.w3.org/TR/css-images-3/#default-sizing)
