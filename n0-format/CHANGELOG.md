# Changelog

Records changes to the format and its public tooling.

## [Unreleased]

- Closed [stroke trims](spec/contour-trim.md#coverage) accept unwrapped
  endpoints. A single stroke can now travel across the seam.
- Added the [Rust SVG preview CLI](tools/n0a-preview/README.md) and
  [rendered edit checks](conformance/check_preview.py) for the Level 1 draft.

- Added editable text and span keys, spatial groups, masks on composed
  visuals, a common transform for artwork and media, continuous RGBA keys,
  and stroke-local contour trim. The [moving card](conformance/composition-card.md)
  exercises these contracts together.
- First [Level 1 review draft](spec/README.md), with a fixed-canvas SVG
  exchange case and source-preserving edit expectations. [Rectangle case](conformance/rectangle.md)
