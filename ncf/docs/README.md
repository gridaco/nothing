# Documentation

The authoring manual covers the ratified 0.9.0 internal rehearsal. This
directory contains its guides and generated reference, along with design
rationale and migration notes. [Online manual](https://nothing.graphics/docs/format) · [Full text](https://nothing.graphics/docs/format/llms-full.txt) · [Format contracts](../spec/README.md)

- [Format reference](reference/index.md) is generated from the [structural model](../spec/scene.webidl) and [source-backed example definitions](../tools/reference/examples.json). It indexes XML elements and attributes, abstract types, and mixins. The normative chapters define evaluation behavior. [Format contracts](../spec/README.md)

- [Guides](guides/index.md) are authored walkthroughs that explain how to make specific edits and predict what moves.

- [Use one image twice](../spec/still-images.md#use-the-same-artwork-twice) as an [image paint](reference/image.md) and a [mesh texture](reference/mesh.md). Try the [linked picture and mask](guides/paints-and-strokes.md#use-an-image-as-paint-or-as-a-mask) or compare [all five formats](../conformance/still-images/README.md).

- [Turn and blink](reference/morph.md) shows how to retime a head turn while keeping the blink on its own keys. The [compact guide](../llms.txt) covers the twelve Level 1 rig chapters. Try [playing a hop twice](reference/action.md), [directing two copies](reference/performance.md) and [tracking a ball](reference/follow.md).

- [Implementation support](../AGENT_READINESS.md) records which hosts validate, render and edit specific operations.

- [Keyword table](vocabulary.md) lists spellings by owner from the [shared inventory](../spec/vocabulary.tsv).

- [Documentation media](media/) contains the checked output manifests, lossless images, and source downloads. Edit the original scene and the sample definitions, then regenerate the bundle. CI renders scenes with their pinned fonts and checks independent pixel observations. The website stages the checked bundle for development and builds. [Published reference examples](../conformance/README.md#published-reference-examples)

- [From .n2.xml to .nothing](n2-xml-migration.md) identifies the legacy readers and the source and layout behavior a migration needs to account for.

- [SVG ↔ .nothing crosswalk](svg-crosswalk.md) maps SVG elements and property families in both conversion directions.

- [Editable text and choreography](text.md) records the design studies behind the [text contract](../spec/text.md), including deferred selectors for words and lines.
- [Text animation in production](text-animation-precedents.md) compares sequenced titles, weighted selection, editable runs and speech-timed highlights.

- [Visual rendering precedents](renderer-precedents.md) traces paint, stroke, coverage and group compositing to the WASM renderer. The [spatial composition](../spec/spatial.md) and [contour trim](../spec/contour-trim.md) chapters give worked edits.
