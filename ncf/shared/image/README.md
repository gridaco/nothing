# NCF still-image reader

The [still-image contract](../../spec/still-images.md) belongs to the format.
The preview and Nothing both use this internal crate for `image` and `mesh`.

- With `default-features = false`, [reference](src/format.rs) checks local
  paths and supported suffixes. The XML readers need no codecs or GPU.
- With `decode`, pass the authored format and the file snapshot to
  [decode](src/decode.rs). The result is a straight sRGB RGBA8 raster or
  an isolated [SVG document](src/svg.rs). A file extension alone never
  establishes that a resource is valid.
- Each codec owns its container checks. [Color conversion](src/color.rs)
  precedes premultiplication. The [GIF canvas](src/gif.rs) and
  [WebP reader](src/webp.rs) are also used by Nothing's media readers.
  Playback, seeking and timeline policies stay in Nothing.
- Keep placement out of the decoder. An SVG paint can use the visible
  bounds and display density, while a mesh uses the same intrinsic
  texture grid for every pose. A raster paint uses a centered cover fit.
  Mesh coordinates remain in pixels.

[Preview adapter](../../tools/ncf-preview/src/render/image.rs) ·
[Nothing adapter](../../../runtime/engine/src/render/ncf/paint/image.rs) ·
[Shared conformance cases](../../conformance/still-images/README.md)

Run `cargo test --locked -p ncf-image` and
`cargo check --locked -p ncf-image --no-default-features` from `ncf/`.
Keep the NCF and Nothing lockfiles in sync when changing codec dependencies.
