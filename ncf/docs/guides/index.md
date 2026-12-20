---
title: Guides and concepts
description: Work through common scene authoring questions.
---

[Make your first scene](./first-scene.md) to save and render a complete still. Then choose an edit or a behavior to follow.

| I want to… | Guide |
| --- | --- |
| Move, rotate, or resize a shape around a chosen point | [Rotate and resize](./rotate-and-resize.md) |
| Draw paths, build a paint stack, or reveal a stroke over distance | [Draw with paints and strokes](./paints-and-strokes.md) |
| Draw a stroke with brush artwork and write the mark on | [Draw a stroke with a brush](./paints-and-strokes.md#draw-a-stroke-with-a-brush) |
| Layer translucent paint or author a controlled color ramp | [Build paint stacks and gradients](./paint-stacks.md) |
| Cut a hole with an editable shape or text range | [Cut geometry with booleans](./cutouts.md) |
| Keep a badge, arrowhead, or label attached to geometry | [Attach a drawable to geometry](./attach-geometry.md) |
| Clip several drawables together, soften the background, or control blending | [Choose a paint scope, mask, or filter](./compositing.md) |
| Animate an authored value and predict an intermediate frame | [Animate a property](./animate-a-property.md) |
| Build and animate a character | [Make a character in Nothing](../../../runtime/docs/character-motion.md) · [Explore editable films](../../../runtime/examples/README.md) |
| Change a blink or a turn independently | [Turn and blink](../reference/morph.md) · [Move one gesture](./animate-a-property.md#retime-one-hop) |
| Give two copies of one character different timing and expressions | [Direct two birds](./sequences-and-audio.md#direct-one-copy) |
| Keep a shadow under a moving object or point an arrow at it | [Follow one axis](../reference/follow.md) · [Aim a pointer](../reference/aim.md) |
| Move or slip a clip and find its nested picture and audio samples | [Place and time nested sequences](./sequences-and-audio.md) |
| Reframe artwork and cut between views | [Frame a scene with cameras](./cameras.md) |
| Edit a title, wrap a paragraph, or reproduce a font layout | [Keep text editable](./editable-text.md) |
| Find the owning source field and interpret a diagnostic | [Edit and diagnose source](./edit-source.md) |

Look up an XML spelling in the [element index](../reference/elements.md) or [attribute index](../reference/attributes.md). Use the [Level 1 specification](../../spec/README.md) for evaluation rules and [the type model](../../spec/type-model.md) for structural details.

## Follow a behavior to its rule and example

Some rules govern the whole picture or source file and have no attribute of their own. Start with the guide for the edit, then use the rule and the observation to check the result.

| Behavior | Edit or field | Rule | Check a sample |
| --- | --- | --- | --- |
| Document extent, source ownership and diagnostics | [First scene](./first-scene.md) · [Source edits](./edit-source.md) · [Scene](../reference/scene.md) | [Canvas and clock](../../spec/README.md#canvas-and-clock) · [Source preservation](../../spec/README.md#source-preserving-editing) · [Diagnostics](../../spec/README.md#diagnostics-and-evidence) | [Viewport exchange and one-value source patch](../../conformance/rectangle.md) |
| Geometry, paint order and operand coverage | [Paint stacks](./paint-stacks.md) · [Cutouts](./cutouts.md) · [Mask](../reference/mask.md) | [Shape evaluation](../../spec/graphics.md#evaluating-a-shape) | [Paint and mask probes](../../conformance/README.md#paint-stacks-strokes-and-mask-coverage) |
| Resize around a fixed local point | [Rotate and resize](./rotate-and-resize.md) · [Registration](../reference/registration.md) | [Size, registration and offset](../../spec/boxed-geometry.md#size-registration-and-offset) | [Centered poses and mounted edges](../../conformance/boxed-geometry/README.md) |
| Source and backdrop scope | [Compositing](./compositing.md) · [Filter](../reference/filter.md) · [Backdrop filter](../reference/backdrop-filter.md) | [Source operation order and backdrop replacement](../../spec/filters.md) | [Frosted panel and isolated read scopes](../../conformance/README.md#layer-effects) |
| Base values and key addresses | [Animate a property](./animate-a-property.md) · [Key](../reference/key.md) | [Key addresses](../../spec/animation.md#key-addresses) · [Track evaluation](../../spec/animation.md#evaluation) | [Seek, repeat and rate changes](../../conformance/README.md#property-animation-cases) |
| Repeated gestures, independent performances and tracking | [Action](../reference/action.md) · [Play](../reference/play.md) · [Performance](../reference/performance.md) | [Character and rig motion](../../spec/README.md#character-and-rig-motion) · [Priority and transitions](../../spec/performances.md#priority-and-transitions) | [Actions, two copies, helpers and interruption](../../conformance/README.md#performances) |
| Nested picture and sound clocks | [Place and time sequences](./sequences-and-audio.md) · [Sequence](../reference/sequence.md) | [Composition sampling](../../spec/sequences.md#resolving-a-composition-at-time-t) · [Audio mixing](../../spec/sequences.md#audio-sampling-and-mixing) | [Moving card offsets](../../conformance/composition-card.md) · [Nothing nested audio probe](../../../runtime/engine/tests/ncf_cutover.rs) |
| Geometry hosts and locator order | [Attach to geometry](./attach-geometry.md) · [Locator](../reference/locator.md) | [Hosts](../../spec/attached-drawables.md#hosts) · [Attachment paint order](../../spec/attached-drawables.md#order-and-compositing) | [Attachment positions, transforms and reports](../../conformance/README.md#running-the-wider-conformance-cases) |
| Local transforms and scene framing | [Frame with cameras](./cameras.md) · [Transform](../reference/transform.md) | [Local to parent](../../spec/spatial.md#local-to-parent) · [Cameras](../../spec/spatial.md#cameras) | [Camera cuts](../../conformance/README.md#camera-cuts) |
| Font matching and fallback | [Reproduce a caption](./editable-text.md#wrap-and-reproduce-a-layout) · [Text fields](../reference/text.md) | [Font selection and layout inputs](../../spec/fonts.md) | [Missing family, fallback and reflow](../../conformance/fonts/README.md) |
| Literal copy, spans and layout | [Replace a word at a key](./editable-text.md#replace-one-word-at-a-key) · [Span](../reference/span.md) | [Copy ownership](../../spec/text.md#content-and-ownership) · [Layout at a sample](../../spec/text.md#layout-at-a-sample) | [Caption and key edits](../../conformance/composition-card.md) |
| Stroke travel and pen lifts | [Reveal a signature](./paints-and-strokes.md#reveal-a-signature-across-a-pen-lift) · [Trim](../reference/trim.md) | [Directed contour and distance](../../spec/contour-trim.md#directed-contour-and-distance) | [Compound trim and signature probes](../../conformance/README.md#published-reference-examples) |
| Brushed marks and the pieces they follow | [Draw a stroke with a brush](./paints-and-strokes.md#draw-a-stroke-with-a-brush) · [Brush](../reference/brush.md) | [Pieces](../../spec/brush-strokes.md#pieces) · [Fitting the artwork](../../spec/brush-strokes.md#fitting-the-artwork) | [Refit, corner and fold observations](../../conformance/README.md#brushed-strokes) |
