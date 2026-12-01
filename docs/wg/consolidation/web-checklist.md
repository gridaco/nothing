---
title: "Web checklist"
description: "The master rung tracker: the HTML, CSS, and SVG surface as bare spec-vocabulary items, each checked when a Chromium-gated rung lands it on the n0 path."
tags:
  - internal
  - wg
  - program
  - consolidation
format: md
---

# Web checklist

One master tracker for the Web surface of the n0 path
(`websem → rframe → n0`) — the SVG engine of record, with the HTML and CSS
surface ahead of it — HTML, CSS, and SVG in one document, because the three
share one cascade and half a vocabulary. Items only, in the platform's
own words, enumerated from the external spec indexes linked at each section
head — never from this tree. A box ticks only when a Chromium-gated rung
lands the named construct at its full listed grammar — where cited
references disagree, the standard-track grammar is the bar, and an
experimental draft grammar does not raise it; a partial admission
stays unchecked — the remaining grammar is remaining work, and a construct's
finer-grained gaps live in their own rows (`<rect>` is landed; `rx`/`ry` are
not). A row ticks only for its own section's index entry: an attribute
spelling and its CSS property twin are separate rows, each ticked on its own
docs-commit evidence. A rung's docs commit ticks its rows. **To *see* what is done, open
[the visual corpus](../../../fixtures/web-first/STATUS.md)** — semantics live
in [the statement of record](../../../n2/crates/n0_cli/README.md), rung history
in [the D-N register](./svg-engine-of-record.md), and no score is computed
from this list (FLIP is unratified).

The [SVG assertion harness](../../../n2/packages/grida-reftest/svg-assertions/README.md)
distinguishes described rendering assertions, named refusals, and unresolved
observations. None of those individual results substitutes for this checklist's
full-grammar tick rule.


## HTML

Source: [the WHATWG HTML Living Standard indexes](https://html.spec.whatwg.org/multipage/indices.html) — current
standard surface; obsolete and non-conforming features excluded.


### HTML elements

- [ ] `<a>`
- [ ] `<abbr>`
- [ ] `<address>`
- [ ] `<area>`
- [ ] `<article>`
- [ ] `<aside>`
- [ ] `<audio>`
- [ ] `<b>`
- [ ] `<base>`
- [ ] `<bdi>`
- [ ] `<bdo>`
- [ ] `<blockquote>`
- [ ] `<body>`
- [ ] `<br>`
- [ ] `<button>`
- [ ] `<canvas>`
- [ ] `<caption>`
- [ ] `<cite>`
- [ ] `<code>`
- [ ] `<col>`
- [ ] `<colgroup>`
- [ ] `<data>`
- [ ] `<datalist>`
- [ ] `<dd>`
- [ ] `<del>`
- [ ] `<details>`
- [ ] `<dfn>`
- [ ] `<dialog>`
- [ ] `<div>`
- [ ] `<dl>`
- [ ] `<dt>`
- [ ] `<em>`
- [ ] `<embed>`
- [ ] `<fieldset>`
- [ ] `<figcaption>`
- [ ] `<figure>`
- [ ] `<footer>`
- [ ] `<form>`
- [ ] `<h1>`
- [ ] `<h2>`
- [ ] `<h3>`
- [ ] `<h4>`
- [ ] `<h5>`
- [ ] `<h6>`
- [ ] `<head>`
- [ ] `<header>`
- [ ] `<hgroup>`
- [ ] `<hr>`
- [ ] `<html>`
- [ ] `<i>`
- [ ] `<iframe>`
- [ ] `<img>`
- [ ] `<input>`
- [ ] `<ins>`
- [ ] `<kbd>`
- [ ] `<label>`
- [ ] `<legend>`
- [ ] `<li>`
- [ ] `<link>`
- [ ] `<main>`
- [ ] `<map>`
- [ ] `<mark>`
- [ ] `<math>`
- [ ] `<menu>`
- [ ] `<meta>`
- [ ] `<meter>`
- [ ] `<nav>`
- [ ] `<noscript>`
- [ ] `<object>`
- [ ] `<ol>`
- [ ] `<optgroup>`
- [ ] `<option>`
- [ ] `<output>`
- [ ] `<p>`
- [ ] `<picture>`
- [ ] `<pre>`
- [ ] `<progress>`
- [ ] `<q>`
- [ ] `<rp>`
- [ ] `<rt>`
- [ ] `<ruby>`
- [ ] `<s>`
- [ ] `<samp>`
- [ ] `<script>`
- [ ] `<search>`
- [ ] `<section>`
- [ ] `<select>`
- [ ] `<selectedcontent>`
- [ ] `<slot>`
- [ ] `<small>`
- [ ] `<source>`
- [ ] `<span>`
- [ ] `<strong>`
- [ ] `<style>`
- [ ] `<sub>`
- [ ] `<summary>`
- [ ] `<sup>`
- [ ] `<svg>`
- [ ] `<table>`
- [ ] `<tbody>`
- [ ] `<td>`
- [ ] `<template>`
- [ ] `<textarea>`
- [ ] `<tfoot>`
- [ ] `<th>`
- [ ] `<thead>`
- [ ] `<time>`
- [ ] `<title>`
- [ ] `<tr>`
- [ ] `<track>`
- [ ] `<u>`
- [ ] `<ul>`
- [ ] `<var>`
- [ ] `<video>`
- [ ] `<wbr>`
- [ ] `autonomous custom elements`


### HTML global attributes

- [ ] `accesskey`
- [ ] `aria-*`
- [ ] `autocapitalize`
- [ ] `autocorrect`
- [ ] `autofocus`
- [ ] `class`
- [ ] `contenteditable`
- [ ] `data-*`
- [ ] `dir`
- [ ] `draggable`
- [ ] `enterkeyhint`
- [ ] `headingoffset`
- [ ] `headingreset`
- [ ] `hidden`
- [ ] `id`
- [ ] `inert`
- [ ] `inputmode`
- [ ] `is`
- [ ] `itemid`
- [ ] `itemprop`
- [ ] `itemref`
- [ ] `itemscope`
- [ ] `itemtype`
- [ ] `lang`
- [ ] `nonce`
- [ ] `popover`
- [ ] `role`
- [ ] `slot`
- [ ] `spellcheck`
- [ ] `style`
- [ ] `tabindex`
- [ ] `title`
- [ ] `translate`
- [ ] `writingsuggestions`
- [ ] `event handler content attributes (on*)`


### HTML attributes

- [ ] `abbr`
- [ ] `accept`
- [ ] `accept-charset`
- [ ] `action`
- [ ] `allow`
- [ ] `allowfullscreen`
- [ ] `alpha`
- [ ] `alt`
- [ ] `as`
- [ ] `async`
- [ ] `autocomplete`
- [ ] `autoplay`
- [ ] `blocking`
- [ ] `charset`
- [ ] `checked`
- [ ] `cite`
- [ ] `closedby`
- [ ] `color`
- [ ] `colorspace`
- [ ] `cols`
- [ ] `colspan`
- [ ] `command`
- [ ] `commandfor`
- [ ] `content`
- [ ] `controls`
- [ ] `coords`
- [ ] `crossorigin`
- [ ] `data`
- [ ] `datetime`
- [ ] `decoding`
- [ ] `default`
- [ ] `defer`
- [ ] `dir`
- [ ] `dirname`
- [ ] `disabled`
- [ ] `download`
- [ ] `enctype`
- [ ] `fetchpriority`
- [ ] `for`
- [ ] `form`
- [ ] `formaction`
- [ ] `formenctype`
- [ ] `formmethod`
- [ ] `formnovalidate`
- [ ] `formtarget`
- [ ] `headers`
- [ ] `height`
- [ ] `high`
- [ ] `href`
- [ ] `hreflang`
- [ ] `http-equiv`
- [ ] `imagesizes`
- [ ] `imagesrcset`
- [ ] `integrity`
- [ ] `ismap`
- [ ] `kind`
- [ ] `label`
- [ ] `list`
- [ ] `loading`
- [ ] `loop`
- [ ] `low`
- [ ] `max`
- [ ] `maxlength`
- [ ] `media`
- [ ] `method`
- [ ] `min`
- [ ] `minlength`
- [ ] `multiple`
- [ ] `muted`
- [ ] `name`
- [ ] `nomodule`
- [ ] `novalidate`
- [ ] `open`
- [ ] `optimum`
- [ ] `pattern`
- [ ] `ping`
- [ ] `placeholder`
- [ ] `playsinline`
- [ ] `popovertarget`
- [ ] `popovertargetaction`
- [ ] `poster`
- [ ] `preload`
- [ ] `readonly`
- [ ] `referrerpolicy`
- [ ] `rel`
- [ ] `required`
- [ ] `reversed`
- [ ] `rows`
- [ ] `rowspan`
- [ ] `sandbox`
- [ ] `scope`
- [ ] `selected`
- [ ] `shadowrootclonable`
- [ ] `shadowrootcustomelementregistry`
- [ ] `shadowrootdelegatesfocus`
- [ ] `shadowrootmode`
- [ ] `shadowrootserializable`
- [ ] `shadowrootslotassignment`
- [ ] `shape`
- [ ] `size`
- [ ] `sizes`
- [ ] `span`
- [ ] `src`
- [ ] `srcdoc`
- [ ] `srclang`
- [ ] `srcset`
- [ ] `start`
- [ ] `step`
- [ ] `target`
- [ ] `title`
- [ ] `type`
- [ ] `usemap`
- [ ] `value`
- [ ] `width`
- [ ] `wrap`


## CSS

Sources: [the W3C CSS property index](https://www.w3.org/Style/CSS/all-properties.en.html) and
[the MDN CSS reference](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference) —
standard-track, non-experimental surface; vendor-prefixed forms
excluded.


### CSS custom properties for cascading variables

- [ ] `--*`


### CSS cascading and inheritance

- [ ] `all`


### CSS box model

- [ ] `margin`
- [ ] `margin-top`
- [ ] `margin-right`
- [ ] `margin-bottom`
- [ ] `margin-left`
- [ ] `padding`
- [ ] `padding-top`
- [ ] `padding-right`
- [ ] `padding-bottom`
- [ ] `padding-left`


### CSS box sizing

- [ ] `width`
- [ ] `height`
- [ ] `min-width`
- [ ] `min-height`
- [ ] `max-width`
- [ ] `max-height`
- [ ] `aspect-ratio`
- [ ] `box-sizing`
- [ ] `contain-intrinsic-size`
- [ ] `contain-intrinsic-width`
- [ ] `contain-intrinsic-height`
- [ ] `contain-intrinsic-block-size`
- [ ] `contain-intrinsic-inline-size`


### CSS display

- [ ] `display`
- [ ] `order`
- [ ] `visibility`


### CSS positioned layout

- [ ] `position`
- [ ] `top`
- [ ] `right`
- [ ] `bottom`
- [ ] `left`
- [ ] `inset`
- [ ] `inset-block`
- [ ] `inset-block-start`
- [ ] `inset-block-end`
- [ ] `inset-inline`
- [ ] `inset-inline-start`
- [ ] `inset-inline-end`
- [ ] `float`
- [ ] `clear`
- [ ] `z-index`


### CSS logical properties and values

- [ ] `block-size`
- [ ] `inline-size`
- [ ] `min-block-size`
- [ ] `min-inline-size`
- [ ] `max-block-size`
- [ ] `max-inline-size`
- [ ] `margin-block`
- [ ] `margin-block-start`
- [ ] `margin-block-end`
- [ ] `margin-inline`
- [ ] `margin-inline-start`
- [ ] `margin-inline-end`
- [ ] `padding-block`
- [ ] `padding-block-start`
- [ ] `padding-block-end`
- [ ] `padding-inline`
- [ ] `padding-inline-start`
- [ ] `padding-inline-end`
- [ ] `border-block`
- [ ] `border-block-start`
- [ ] `border-block-end`
- [ ] `border-block-color`
- [ ] `border-block-start-color`
- [ ] `border-block-end-color`
- [ ] `border-block-style`
- [ ] `border-block-start-style`
- [ ] `border-block-end-style`
- [ ] `border-block-width`
- [ ] `border-block-start-width`
- [ ] `border-block-end-width`
- [ ] `border-inline`
- [ ] `border-inline-start`
- [ ] `border-inline-end`
- [ ] `border-inline-color`
- [ ] `border-inline-start-color`
- [ ] `border-inline-end-color`
- [ ] `border-inline-style`
- [ ] `border-inline-start-style`
- [ ] `border-inline-end-style`
- [ ] `border-inline-width`
- [ ] `border-inline-start-width`
- [ ] `border-inline-end-width`
- [ ] `border-start-start-radius`
- [ ] `border-start-end-radius`
- [ ] `border-end-start-radius`
- [ ] `border-end-end-radius`


### CSS flexible box layout

- [ ] `flex`
- [ ] `flex-basis`
- [ ] `flex-direction`
- [ ] `flex-flow`
- [ ] `flex-grow`
- [ ] `flex-shrink`
- [ ] `flex-wrap`


### CSS grid layout

- [ ] `grid`
- [ ] `grid-area`
- [ ] `grid-auto-columns`
- [ ] `grid-auto-flow`
- [ ] `grid-auto-rows`
- [ ] `grid-column`
- [ ] `grid-column-start`
- [ ] `grid-column-end`
- [ ] `grid-row`
- [ ] `grid-row-start`
- [ ] `grid-row-end`
- [ ] `grid-template`
- [ ] `grid-template-areas`
- [ ] `grid-template-columns`
- [ ] `grid-template-rows`


### CSS box alignment

- [ ] `align-content`
- [ ] `align-items`
- [ ] `align-self`
- [ ] `justify-content`
- [ ] `justify-items`
- [ ] `justify-self`
- [ ] `place-content`
- [ ] `place-items`
- [ ] `place-self`
- [ ] `gap`
- [ ] `row-gap`
- [ ] `column-gap`


### CSS multi-column layout

- [ ] `columns`
- [ ] `column-count`
- [ ] `column-width`
- [ ] `column-fill`
- [ ] `column-span`
- [ ] `column-rule`
- [ ] `column-rule-color`
- [ ] `column-rule-style`
- [ ] `column-rule-width`


### CSS table

- [ ] `border-collapse`
- [ ] `border-spacing`
- [ ] `caption-side`
- [ ] `empty-cells`
- [ ] `table-layout`


### CSS fragmentation

- [ ] `box-decoration-break`
- [ ] `break-after`
- [ ] `break-before`
- [ ] `break-inside`
- [ ] `orphans`
- [ ] `widows`


### CSS paged media

- [ ] `page`


### CSS backgrounds and borders

- [ ] `background`
- [ ] `background-attachment`
- [ ] `background-clip`
- [ ] `background-color`
- [ ] `background-image`
- [ ] `background-origin`
- [ ] `background-position`
- [ ] `background-position-x`
- [ ] `background-position-y`
- [ ] `background-repeat`
- [ ] `background-size`
- [ ] `border`
- [ ] `border-color`
- [ ] `border-style`
- [ ] `border-width`
- [ ] `border-top`
- [ ] `border-top-color`
- [ ] `border-top-style`
- [ ] `border-top-width`
- [ ] `border-right`
- [ ] `border-right-color`
- [ ] `border-right-style`
- [ ] `border-right-width`
- [ ] `border-bottom`
- [ ] `border-bottom-color`
- [ ] `border-bottom-style`
- [ ] `border-bottom-width`
- [ ] `border-left`
- [ ] `border-left-color`
- [ ] `border-left-style`
- [ ] `border-left-width`
- [ ] `border-radius`
- [ ] `border-top-left-radius`
- [ ] `border-top-right-radius`
- [ ] `border-bottom-right-radius`
- [ ] `border-bottom-left-radius`
- [ ] `border-image`
- [ ] `border-image-source`
- [ ] `border-image-slice`
- [ ] `border-image-width`
- [ ] `border-image-outset`
- [ ] `border-image-repeat`
- [ ] `box-shadow`


### CSS color

- [ ] `color`
- [ ] `color-scheme`
- [ ] `dynamic-range-limit`
- [ ] `forced-color-adjust`
- [ ] `opacity`
- [ ] `print-color-adjust`

> **2026-08-31 close:** the property closes at its complete admitted
> `<alpha-value>` grammar and applicability. Chromium folds element opacity by
> recorded paint/effect structure, not by visible pixels: a valid selected
> transparent paint remains a pass, while `none`, an invalid URL without a
> fallback, and zero stroke width do not. Non-identity opacity on non-pruned
> paintless geometry remains a fold barrier; zero-extent, empty, or
> display-pruned geometry does not. A `<line>`'s valid fill selection is a pass
> even though its fill covers no pixels, so default fill plus stroke uses an
> isolated layer while explicit `fill="none"` leaves the stroke fold. Separate
> exact attribute and CSS cells carry the repaired line route; the existing
> grammar, root, host, group, gradient, transform, and instance cells carry the
> rest. The former line-coverage refusal graduates.

> **2026-09-13 reopen:** the numeric grammar remains admitted, but ordinary
> isolated paint-server sources need a complete drawable enclosure. The
> [source-precision repair](https://github.com/gridaco/nothing/issues/136)
> restores the retained circle/pattern/radial examples and guards the wider
> source profiles by name. Honored path and nested-source combinations remain
> refused without an independent source-composition row, so the property is
> partial under the existing full-applicability rule.


### CSS images

- [ ] `image-orientation`
- [ ] `image-rendering`
- [ ] `object-fit`
- [ ] `object-position`


### CSS shapes

- [ ] `shape-outside`
- [ ] `shape-margin`
- [ ] `shape-image-threshold`


### CSS masking

- [ ] `clip-path`
- [ ] `clip-rule`

> **2026-08-24 split:** the URL/`none` part of `clip-path` now enters through
> the pinned cascade on non-root SVG targets, including presentation hints,
> inline style, stylesheets, the `-webkit-` alias, `var()`, and normal cascade
> precedence. The row stays open for basic shapes, geometry boxes, the root
> CSS-layer route, external and cyclic resources, and Chromium's raster-mask
> strategies. The `clip-rule` property stays open because this Servo-mode
> Stylo pin has no such longhand; its CSS ingresses are quarantined rather
> than matched outside the cascade. The presentation-attribute evidence is
> recorded below.

- [ ] `mask`
- [ ] `mask-image`
- [ ] `mask-mode`
- [ ] `mask-position`
- [ ] `mask-size`
- [ ] `mask-repeat`
- [ ] `mask-origin`
- [ ] `mask-clip`
- [ ] `mask-composite`
- [ ] `mask-type`
- [ ] `mask-border`
- [ ] `mask-border-source`
- [ ] `mask-border-mode`
- [ ] `mask-border-slice`
- [ ] `mask-border-width`
- [ ] `mask-border-outset`
- [ ] `mask-border-repeat`

> **2026-08-24 split:** same-document SVG image masks now render through the
> direct presentation-attribute route described below. Every CSS mask-family
> row remains open: this Servo-mode Stylo pin furnishes no computed mask route
> the compiler can consume, so authored declarations are quarantined by name
> across style attributes, stylesheets, shorthands, longhands, border
> longhands, and the `-webkit-mask-image` alias. No matcher was added around
> the cascade. `mask-border-mode`, present in CSS Masking Level 1, is added to
> the checklist here; it was missing from the earlier enumeration.


### Filter effects

- [ ] `filter`
- [ ] `backdrop-filter`
- [ ] `color-interpolation-filters`
- [ ] `flood-color`
- [ ] `flood-opacity`
- [ ] `lighting-color`

> **2026-08-25 split:** same-document SVG resource filters now enter through
> the direct presentation-attribute route recorded below. The CSS `filter`
> row stays open: the pinned Servo-mode cascade represents filter functions
> but not the URL variant needed by an SVG resource, and function lists are a
> separate unresolved operation grammar. Authored declarations are therefore
> quarantined by name rather than matched by a second cascade. The other four
> filter-effect properties are Gecko-only at this Stylo pin and also remain
> open. The direct `feFlood` and `feDiffuseLighting` attribute routes now carry
> admitted subsets, but neither creates a CSS computed-value route or changes
> these property rows.


### Compositing and blending

- [ ] `mix-blend-mode`
- [ ] `background-blend-mode`
- [ ] `isolation`

> B1 admits a bounded static SVG group-composition slice through the existing
> cascade: normal/multiply/screen and explicit isolation, with one combined
> group-opacity operation. These are CSS properties, not SVG presentation
> attributes. All three rows remain open: the other live blend values,
> source/effect precision profiles, resource programs, animation and HTML
> exterior-backdrop composition are not complete; `background-blend-mode` is
> untouched. The [admitted slice](../../../n2/crates/n0_cli/README.md) names the
> boundaries, and the [B1 evidence](./svg-engine-of-record.md#b1-svg-group-blending)
> records the measured split. Partial coverage is not a tick under
> gridaco/nothing#81/#89/#90.
> The [B2a source-extent correction](./svg-engine-of-record.md#b2a-linear-gradient-blend-source-extents)
> adds exact off-phase gradient controls and narrows unproved source
> combinations by name. It closes a silent-pixel defect, not these rows.
> The [B2b source-domain rung](./svg-engine-of-record.md#b2b-complete-blend-source-domains)
> now carries a resolved invisible solid stroke's source contribution beside a
> live rectangular linear fill. Its forty-four exact cells remove two bounded
> refusals; wider source spaces and blend values still prevent a tick.
> Its [sibling-extent follow-on](./svg-engine-of-record.md#b2b-sibling-extent-follow-on)
> distinguishes selected transparent paint from absent paint on non-painted
> rectangle siblings, with seventy exact cells and four refusal promotions.
> Zero-element-opacity and wider source profiles remain guarded; no row ticks.


### CSS fonts

- [ ] `font`
- [ ] `font-family`
- [ ] `font-size`
- [ ] `font-size-adjust`
- [ ] `font-stretch`
- [ ] `font-style`
- [ ] `font-weight`
- [ ] `font-feature-settings`
- [ ] `font-variation-settings`
- [ ] `font-kerning`
- [ ] `font-language-override`
- [ ] `font-optical-sizing`
- [ ] `font-palette`
- [ ] `font-synthesis`
- [ ] `font-synthesis-small-caps`
- [ ] `font-synthesis-style`
- [ ] `font-synthesis-weight`
- [ ] `font-variant`
- [ ] `font-variant-alternates`
- [ ] `font-variant-caps`
- [ ] `font-variant-east-asian`
- [ ] `font-variant-emoji`
- [ ] `font-variant-ligatures`
- [ ] `font-variant-numeric`
- [ ] `font-variant-position`

> **2026-08-31 text safety split:** the one declared-font SVG run now admits a
> narrowly proved CSS `font-size` source profile: direct finite non-negative
> `px` declarations that survive the pinned Stylo quantizer unchanged and are
> integer multiples of five, including inline style, author-sheet precedence,
> and transparent inheritance. The separate SVG presentation-attribute route
> additionally admits unitless numbers; non-zero unitless CSS declarations are
> not CSS `font-size` values. The full listed grammar remains open:
> percentages, wider units, math, variables, escapes, CSS-wide behavior, and
> shorthand interaction are guarded source families rather than supported
> values. The `font` shorthand and every represented font fact the v0 run does
> not carry refuse by stable text-specific name. No CSS-font row ticks.

> **2026-09-03 family-list split:** T5a preserves the computed ordered family
> list across presentation, inline-style, stylesheet, and inherited ingress,
> then selects the first unique named match from exact host-declared resources.
> Missing names fall through; request order beats environment order; ASCII and
> measured BMP simple case folds match. Generic mapping, same-family descriptor
> selection, synthesis, and missing-glyph fallback remain typed refusals. This
> is a bounded selection checkpoint, not the complete CSS grammar, so
> `font-family` stays open.

> **2026-09-03 exact-face split:** T5b carries one complete static
> weight/stretch/style tuple through the same cascade and selects one exact
> host-declared face inside the first reached named family. The exact cell
> covers six weight, four style, five stretch, and one full-tuple branch across
> inline CSS, author sheets, inheritance, numeric/keyword aliases, and relative
> weight. Fractional weights, arbitrary stretch percentages, oblique angles,
> descriptor ranges, directional nearest-face matching, synthesis, and
> variation remain named boundaries. The listed standard-track grammars are
> therefore incomplete: `font-weight`, `font-style`, and `font-stretch` all
> stay open independently of their SVG attribute twins.

> **2026-09-04 cluster-fallback split:** T6 walks the computed ordered family
> list once per complete admitted shaping cluster. Each reached named family
> repeats static nearest-face matching; a face is accepted only when it shapes
> the complete cluster without a missing glyph. A miss advances to the next
> family, never another descriptor in the same family, and a base never splits
> from its combining mark. One exact cell crosses presentation, inline, and
> inherited family ingress plus source-run, positioned-chunk, transform, and
> `<use>` consumers. Generic/system fallback, synthesis, wider repertoire and
> shaping controls, dynamic font loading, and the complete listed grammar
> remain open, so `font-family` and every descriptor row stay unchecked.


### CSS text

- [ ] `hanging-punctuation`
- [ ] `hyphenate-character`
- [ ] `hyphenate-limit-chars`
- [ ] `hyphens`
- [ ] `letter-spacing`
- [ ] `line-break`
- [ ] `overflow-wrap`
- [ ] `tab-size`
- [ ] `text-align`
- [ ] `text-align-last`
- [ ] `text-autospace`
- [ ] `text-indent`
- [ ] `text-justify`
- [ ] `text-transform`
- [ ] `text-wrap`
- [ ] `text-wrap-mode`
- [ ] `text-wrap-style`
- [ ] `white-space`
- [ ] `white-space-collapse`
- [ ] `word-break`
- [ ] `word-spacing`

> **2026-08-31 text safety split:** authored spacing, writing-mode, baseline,
> white-space, decoration, and related text-layout declarations are
> now quarantined at a visible `<text>` node through direct, ancestor, and
> stylesheet ingresses. Chromium probes found silent differences before the
> patrol — `letter-spacing` changed 200 pixels and vertical writing mode 1,520,
> both at maximum channel delta 255 — but the v0 text artifact still carries
> none of this vocabulary. These are registered refusals, not admissions, so
> no CSS-text row ticks.


### CSS text decoration

- [ ] `text-decoration`
- [ ] `text-decoration-line`
- [ ] `text-decoration-color`
- [ ] `text-decoration-style`
- [ ] `text-decoration-thickness`
- [ ] `text-decoration-skip-ink`
- [ ] `text-underline-offset`
- [ ] `text-underline-position`
- [ ] `text-emphasis`
- [ ] `text-emphasis-color`
- [ ] `text-emphasis-position`
- [ ] `text-emphasis-style`
- [ ] `text-shadow`


### CSS writing modes

- [ ] `direction`
- [ ] `text-combine-upright`
- [ ] `text-orientation`
- [ ] `unicode-bidi`
- [ ] `writing-mode`


### CSS inline layout

- [ ] `alignment-baseline`
- [ ] `baseline-shift`
- [ ] `baseline-source`
- [ ] `dominant-baseline`
- [ ] `initial-letter`
- [ ] `line-height`
- [ ] `text-box`
- [ ] `text-box-edge`
- [ ] `text-box-trim`
- [ ] `vertical-align`


### CSS ruby annotation layout

- [ ] `ruby-align`
- [ ] `ruby-overhang`
- [ ] `ruby-position`


### CSS lists and counters

- [ ] `list-style`
- [ ] `list-style-image`
- [ ] `list-style-position`
- [ ] `list-style-type`
- [ ] `counter-increment`
- [ ] `counter-reset`
- [ ] `counter-set`


### CSS generated content

- [ ] `content`
- [ ] `quotes`


### CSS overflow

- [ ] `overflow`
- [ ] `overflow-x`
- [ ] `overflow-y`
- [ ] `overflow-block`
- [ ] `overflow-inline`
- [ ] `overflow-clip-margin`
- [ ] `text-overflow`
- [ ] `line-clamp`
- [ ] `scroll-behavior`
- [ ] `scrollbar-gutter`


### CSS scroll snap

- [ ] `scroll-snap-type`
- [ ] `scroll-snap-align`
- [ ] `scroll-snap-stop`
- [ ] `scroll-margin`
- [ ] `scroll-margin-top`
- [ ] `scroll-margin-right`
- [ ] `scroll-margin-bottom`
- [ ] `scroll-margin-left`
- [ ] `scroll-margin-block`
- [ ] `scroll-margin-block-start`
- [ ] `scroll-margin-block-end`
- [ ] `scroll-margin-inline`
- [ ] `scroll-margin-inline-start`
- [ ] `scroll-margin-inline-end`
- [ ] `scroll-padding`
- [ ] `scroll-padding-top`
- [ ] `scroll-padding-right`
- [ ] `scroll-padding-bottom`
- [ ] `scroll-padding-left`
- [ ] `scroll-padding-block`
- [ ] `scroll-padding-block-start`
- [ ] `scroll-padding-block-end`
- [ ] `scroll-padding-inline`
- [ ] `scroll-padding-inline-start`
- [ ] `scroll-padding-inline-end`


### CSS scroll anchoring

- [ ] `overflow-anchor`


### CSS overscroll behavior

- [ ] `overscroll-behavior`
- [ ] `overscroll-behavior-x`
- [ ] `overscroll-behavior-y`
- [ ] `overscroll-behavior-block`
- [ ] `overscroll-behavior-inline`


### CSS scrollbars styling

- [ ] `scrollbar-color`
- [ ] `scrollbar-width`


### CSS transforms

- [ ] `transform`
- [ ] `transform-box`
- [ ] `transform-origin`
- [ ] `transform-style`
- [ ] `translate`
- [ ] `rotate`
- [ ] `scale`
- [ ] `perspective`
- [ ] `perspective-origin`
- [ ] `backface-visibility`


### CSS motion path

- [ ] `offset`
- [ ] `offset-anchor`
- [ ] `offset-distance`
- [ ] `offset-path`
- [ ] `offset-position`
- [ ] `offset-rotate`


### CSS transitions

- [ ] `transition`
- [ ] `transition-behavior`
- [ ] `transition-delay`
- [ ] `transition-duration`
- [ ] `transition-property`
- [ ] `transition-timing-function`


### CSS animations

- [ ] `animation`
- [ ] `animation-composition`
- [ ] `animation-delay`
- [ ] `animation-direction`
- [ ] `animation-duration`
- [ ] `animation-fill-mode`
- [ ] `animation-iteration-count`
- [ ] `animation-name`
- [ ] `animation-play-state`
- [ ] `animation-timeline`
- [ ] `animation-timing-function`


### CSS scroll-driven animations

- [ ] `animation-range`
- [ ] `animation-range-start`
- [ ] `animation-range-end`
- [ ] `scroll-timeline`
- [ ] `scroll-timeline-axis`
- [ ] `scroll-timeline-name`
- [ ] `view-timeline`
- [ ] `view-timeline-axis`
- [ ] `view-timeline-inset`
- [ ] `view-timeline-name`
- [ ] `timeline-scope`


### CSS view transitions

- [ ] `view-transition-class`
- [ ] `view-transition-name`


### CSS anchor positioning

- [ ] `anchor-name`
- [ ] `anchor-scope`
- [ ] `position-anchor`
- [ ] `position-area`
- [ ] `position-try`
- [ ] `position-try-fallbacks`
- [ ] `position-try-order`
- [ ] `position-visibility`


### CSS basic user interface

- [ ] `accent-color`
- [ ] `appearance`
- [ ] `caret-color`
- [ ] `cursor`
- [ ] `field-sizing`
- [ ] `outline`
- [ ] `outline-color`
- [ ] `outline-offset`
- [ ] `outline-style`
- [ ] `outline-width`
- [ ] `pointer-events`
- [ ] `resize`
- [ ] `user-select`


### Pointer events

- [ ] `touch-action`


### CSS containment and container queries

- [ ] `contain`
- [ ] `content-visibility`
- [ ] `container`
- [ ] `container-name`
- [ ] `container-type`


### CSS will change

- [ ] `will-change`


### CSS viewport

- [ ] `zoom`


### MathML Core

- [ ] `math-depth`
- [ ] `math-shift`
- [ ] `math-style`


### CSS speech

- [ ] `speak`


### SVG presentation properties

- [ ] `cx`
- [ ] `cy`
- [ ] `r`

> **2026-08-22 split:** the CSS twins remain open at the pinned Stylo cap:
> this build has no `cx`/`cy`/`r` longhands, and both authored CSS ingresses
> are quarantined rather than matched outside the cascade. The attribute-rung
> evidence is recorded with the presentation-attribute rows below.

- [ ] `rx`
- [ ] `ry`
- [ ] `x`
- [ ] `y`

> **2026-08-22 split:** the CSS `x`/`y` twins remain open at the pinned Stylo
> cap. Chromium honors both authored CSS ingresses (measured, not celled),
> while this build has no corresponding longhands; the ingresses now refuse by
> name rather than painting the attribute position. The attribute-rung evidence
> is recorded below.

- [ ] `d`

> **2026-08-23 split:** the CSS property remains open at the pinned Stylo cap:
> this build has no `d` longhand, and the stylesheet and inline-style ingresses
> remain quarantined by name rather than matched outside the cascade. The
> presentation attribute closes independently below.

- [x] `fill`
- [x] `fill-opacity`
- [x] `fill-rule`
- [x] `stroke`
- [ ] `stroke-width`
- [x] `stroke-opacity`
- [x] `stroke-dasharray`
- [ ] `stroke-dashoffset`
- [x] `stroke-linecap`
- [x] `stroke-linejoin`
- [x] `stroke-miterlimit`
- [ ] `marker`
- [ ] `marker-start`
- [ ] `marker-mid`
- [ ] `marker-end`

> **2026-08-28 split:** the CSS property quartet stays open at the pinned
> Stylo cap. This build has no `marker-*` longhands, and authored CSS ingress
> refuses rather than growing a matcher around the cascade. The direct
> presentation-attribute route is recorded independently below; Chromium's
> bare `marker` attribute is inert and has its own drop cell.

- [ ] `paint-order`

> **2026-09-05 attribute/property split:** the CSS property remains open at
> the pinned Stylo cap. This build has no Servo `paint-order` longhand, and
> authored inline or stylesheet declarations refuse by stable property name
> instead of entering a matcher beside the cascade. The direct SVG
> presentation-attribute spelling is an independent row and closes below.

- [x] `path-length`
- [ ] `color-interpolation`
- [ ] `shape-rendering`
- [ ] `text-rendering`
- [ ] `text-anchor`
- [ ] `vector-effect`

> **2026-09-05 attribute/property split:** the CSS property remains open at
> the pinned Stylo cap: this build has no Servo `vector-effect` longhand, and
> authored inline or stylesheet declarations refuse by stable property name
> instead of entering a second matcher. The direct presentation-attribute
> spelling is an independent row and closes below.
- [ ] `stop-color`
- [ ] `stop-opacity`


### CSS selectors and combinators

- [ ] `*`
- [ ] `E`
- [ ] `.class`
- [ ] `#id`
- [ ] `[attr]`
- [ ] `[attr=value]`
- [ ] `[attr~=value]`
- [ ] `[attr|=value]`
- [ ] `[attr^=value]`
- [ ] `[attr$=value]`
- [ ] `[attr*=value]`
- [ ] `[attr=value i]`
- [ ] `[attr=value s]`
- [ ] `E F`
- [ ] `E > F`
- [ ] `E + F`
- [ ] `E ~ F`
- [ ] `ns|E`
- [ ] `A, B`
- [ ] `&`


### CSS pseudo-classes

- [ ] `:active`
- [ ] `:active-view-transition`
- [ ] `:active-view-transition-type()`
- [ ] `:any-link`
- [ ] `:autofill`
- [ ] `:blank`
- [ ] `:buffering`
- [ ] `:checked`
- [ ] `:current`
- [ ] `:default`
- [ ] `:defined`
- [ ] `:dir()`
- [ ] `:disabled`
- [ ] `:empty`
- [ ] `:enabled`
- [ ] `:first`
- [ ] `:first-child`
- [ ] `:first-of-type`
- [ ] `:focus`
- [ ] `:focus-visible`
- [ ] `:focus-within`
- [ ] `:fullscreen`
- [ ] `:future`
- [ ] `:has()`
- [ ] `:has-slotted`
- [ ] `:heading`
- [ ] `:heading()`
- [ ] `:host`
- [ ] `:host()`
- [ ] `:host-context()`
- [ ] `:hover`
- [ ] `:in-range`
- [ ] `:indeterminate`
- [ ] `:invalid`
- [ ] `:is()`
- [ ] `:lang()`
- [ ] `:last-child`
- [ ] `:last-of-type`
- [ ] `:left`
- [ ] `:link`
- [ ] `:local-link`
- [ ] `:modal`
- [ ] `:muted`
- [ ] `:not()`
- [ ] `:nth-child()`
- [ ] `:nth-last-child()`
- [ ] `:nth-last-of-type()`
- [ ] `:nth-of-type()`
- [ ] `:only-child`
- [ ] `:only-of-type`
- [ ] `:open`
- [ ] `:optional`
- [ ] `:out-of-range`
- [ ] `:past`
- [ ] `:paused`
- [ ] `:picture-in-picture`
- [ ] `:placeholder-shown`
- [ ] `:playing`
- [ ] `:popover-open`
- [ ] `:read-only`
- [ ] `:read-write`
- [ ] `:required`
- [ ] `:right`
- [ ] `:root`
- [ ] `:scope`
- [ ] `:seeking`
- [ ] `:stalled`
- [ ] `:state()`
- [ ] `:target`
- [ ] `:target-current`
- [ ] `:user-invalid`
- [ ] `:user-valid`
- [ ] `:valid`
- [ ] `:visited`
- [ ] `:volume-locked`
- [ ] `:where()`
- [ ] `:xr-overlay`


### CSS pseudo-elements

- [ ] `::after`
- [ ] `::backdrop`
- [ ] `::before`
- [ ] `::checkmark`
- [ ] `::column`
- [ ] `::cue`
- [ ] `::cue()`
- [ ] `::details-content`
- [ ] `::file-selector-button`
- [ ] `::first-letter`
- [ ] `::first-line`
- [ ] `::grammar-error`
- [ ] `::highlight()`
- [ ] `::marker`
- [ ] `::part()`
- [ ] `::picker()`
- [ ] `::picker-icon`
- [ ] `::placeholder`
- [ ] `::scroll-button()`
- [ ] `::scroll-marker`
- [ ] `::scroll-marker-group`
- [ ] `::selection`
- [ ] `::slotted()`
- [ ] `::spelling-error`
- [ ] `::target-text`
- [ ] `::view-transition`
- [ ] `::view-transition-group()`
- [ ] `::view-transition-image-pair()`
- [ ] `::view-transition-new()`
- [ ] `::view-transition-old()`


### CSS at-rules

- [ ] `@annotation`
- [ ] `@character-variant`
- [ ] `@charset`
- [ ] `@container`
- [ ] `@counter-style`
- [ ] `@font-face`
- [ ] `@font-feature-values`
- [ ] `@font-palette-values`
- [ ] `@historical-forms`
- [ ] `@import`
- [ ] `@keyframes`
- [ ] `@layer`
- [ ] `@media`
- [ ] `@namespace`
- [ ] `@ornaments`
- [ ] `@page`
- [ ] `@position-try`
- [ ] `@property`
- [ ] `@scope`
- [ ] `@starting-style`
- [ ] `@styleset`
- [ ] `@stylistic`
- [ ] `@supports`
- [ ] `@swash`
- [ ] `@view-transition`


### CSS value functions

- [ ] `anchor()`
- [ ] `anchor-size()`
- [ ] `translate()`
- [ ] `translate3d()`
- [ ] `translateX()`
- [ ] `translateY()`
- [ ] `translateZ()`
- [ ] `rotate()`
- [ ] `rotate3d()`
- [ ] `rotateX()`
- [ ] `rotateY()`
- [ ] `rotateZ()`
- [ ] `scale()`
- [ ] `scale3d()`
- [ ] `scaleX()`
- [ ] `scaleY()`
- [ ] `scaleZ()`
- [ ] `skew()`
- [ ] `skewX()`
- [ ] `skewY()`
- [ ] `matrix()`
- [ ] `matrix3d()`
- [ ] `perspective()`
- [ ] `calc()`
- [ ] `calc-size()`
- [ ] `min()`
- [ ] `max()`
- [ ] `clamp()`
- [ ] `round()`
- [ ] `mod()`
- [ ] `rem()`
- [ ] `progress()`
- [ ] `sin()`
- [ ] `cos()`
- [ ] `tan()`
- [ ] `asin()`
- [ ] `acos()`
- [ ] `atan()`
- [ ] `atan2()`
- [ ] `pow()`
- [ ] `sqrt()`
- [ ] `hypot()`
- [ ] `log()`
- [ ] `exp()`
- [ ] `abs()`
- [ ] `sign()`
- [ ] `blur()`
- [ ] `brightness()`
- [ ] `contrast()`
- [ ] `drop-shadow()`
- [ ] `grayscale()`
- [ ] `hue-rotate()`
- [ ] `invert()`
- [ ] `opacity()`
- [ ] `saturate()`
- [ ] `sepia()`
- [ ] `rgb()`
- [ ] `hsl()`
- [ ] `hwb()`
- [ ] `lab()`
- [ ] `lch()`
- [ ] `oklab()`
- [ ] `oklch()`
- [ ] `color()`
- [ ] `color-mix()`
- [ ] `contrast-color()`
- [ ] `device-cmyk()`
- [ ] `alpha()`
- [ ] `light-dark()`
- [ ] `dynamic-range-limit-mix()`
- [ ] `linear-gradient()`
- [ ] `radial-gradient()`
- [ ] `conic-gradient()`
- [ ] `repeating-linear-gradient()`
- [ ] `repeating-radial-gradient()`
- [ ] `repeating-conic-gradient()`
- [ ] `image()`
- [ ] `image-set()`
- [ ] `cross-fade()`
- [ ] `element()`
- [ ] `paint()`
- [ ] `counter()`
- [ ] `counters()`
- [ ] `symbols()`
- [ ] `circle()`
- [ ] `ellipse()`
- [ ] `inset()`
- [ ] `rect()`
- [ ] `xywh()`
- [ ] `polygon()`
- [ ] `path()`
- [ ] `shape()`
- [ ] `ray()`
- [ ] `attr()`
- [ ] `env()`
- [ ] `url()`
- [ ] `var()`
- [ ] `fit-content()`
- [ ] `minmax()`
- [ ] `repeat()`
- [ ] `stylistic()`
- [ ] `styleset()`
- [ ] `character-variant()`
- [ ] `swash()`
- [ ] `ornaments()`
- [ ] `annotation()`
- [ ] `palette-mix()`
- [ ] `linear()`
- [ ] `cubic-bezier()`
- [ ] `steps()`
- [ ] `scroll()`
- [ ] `view()`
- [ ] `layer()`


### CSS units and value types

- [ ] `px`
- [ ] `cm`
- [ ] `mm`
- [ ] `Q`
- [ ] `in`
- [ ] `pt`
- [ ] `pc`
- [ ] `em`
- [ ] `rem`
- [ ] `ex`
- [ ] `rex`
- [ ] `cap`
- [ ] `rcap`
- [ ] `ch`
- [ ] `rch`
- [ ] `ic`
- [ ] `ric`
- [ ] `lh`
- [ ] `rlh`
- [ ] `vw`
- [ ] `vh`
- [ ] `vi`
- [ ] `vb`
- [ ] `vmin`
- [ ] `vmax`
- [ ] `svw`
- [ ] `svh`
- [ ] `svi`
- [ ] `svb`
- [ ] `svmin`
- [ ] `svmax`
- [ ] `lvw`
- [ ] `lvh`
- [ ] `lvi`
- [ ] `lvb`
- [ ] `lvmin`
- [ ] `lvmax`
- [ ] `dvw`
- [ ] `dvh`
- [ ] `dvi`
- [ ] `dvb`
- [ ] `dvmin`
- [ ] `dvmax`
- [ ] `cqw`
- [ ] `cqh`
- [ ] `cqi`
- [ ] `cqb`
- [ ] `cqmin`
- [ ] `cqmax`
- [ ] `deg`
- [ ] `grad`
- [ ] `rad`
- [ ] `turn`
- [ ] `s`
- [ ] `ms`
- [ ] `Hz`
- [ ] `kHz`
- [ ] `dpi`
- [ ] `dpcm`
- [ ] `dppx`
- [ ] `x`
- [ ] `fr`
- [ ] `%`
- [ ] `inherit`
- [ ] `initial`
- [ ] `unset`
- [ ] `revert`
- [ ] `revert-layer`


## SVG

Sources: [the SVG 2 element index](https://svgwg.org/svg2-draft/eltindex.html),
[attribute index](https://svgwg.org/svg2-draft/attindex.html), and
[property index](https://svgwg.org/svg2-draft/propidx.html) —
including the Filter Effects primitives and the SMIL animation
elements the element index carries — plus
[the MDN SVG attribute reference](https://developer.mozilla.org/en-US/docs/Web/SVG/Reference/Attribute)
for attributes the platform ships ahead of the SVG 2 indexes.


### SVG elements

- [x] `<a>`
- [ ] `<animate>`
- [ ] `<animateMotion>`
- [ ] `<animateTransform>`
- [x] `<circle>`
- [ ] `<clipPath>`

> **2026-08-24 split:** direct admitted geometry and `<use>` contributors now
> form Chromium-gated path unions, and chained resources form intersections.
> The element stays open because visible text, a child carrying its own clip,
> animation, and the 43-or-more-contributor route switch Chromium to a raster
> mask that the resolved contract deliberately cannot express.

- [x] `<defs>`
- [x] `<desc>`
- [x] `<ellipse>`
- [x] `<feBlend>`

> **2026-08-26 close:** `feBlend` carries the complete static sixteen-mode
> Compositing Level 1 vocabulary over two checked image inputs. Chromium-baked
> evidence covers opaque and translucent arithmetic, foreground/backdrop
> order, graph fallbacks and result reuse, both filter color spaces, hard
> regions and primitive units, source shapes and paint servers, `<use>`,
> `viewBox`, safe mappings, opacity and mask order, and neighboring admitted
> filter operations. General target mappings, geometric clipping, and the
> independently discovered translucent-source multi-input composition class
> refuse by three stable precision names before paint. Shared graph, region,
> interpolation, filter-resource, and dynamics rows remain open.
> Hosted x86 initially contradicted the ARM-local blend result in eight cells.
> The pinned backend's low-precision path divides by 255 exactly on NEON but
> approximates that step as division by 256 on x86. Nine modes now state their
> exact byte-domain arithmetic; the seven high-precision modes remain native.
> That repair removed seven failures and every opaque mismatch. One translucent
> atlas remained at 2,816 pixels / delta 1 across eleven mode tiles, locating a
> separate final sRGB layer-restore split. A blend-scoped exact restore closes
> it and clears across later color-space conversion. The complete 572-cell
> gate is exact on ARM and hosted x86 with no tolerance. Restoring the
> approximate division made twelve blend cells fail locally, up to 4,096
> pixels / delta 3; restoring exact arithmetic returned the gate to green.
- [x] `<feColorMatrix>`
- [x] `<feComponentTransfer>`
- [x] `<feComposite>`
- [x] `<feConvolveMatrix>`

> **2026-08-27 close/split:** `feConvolveMatrix` carries Chromium's complete
> static convolution behavior: rectangular kernels through 256 coefficients,
> kernel reversal, divisor and bias arithmetic, asymmetric targets, all three
> edge modes, alpha preservation, both filter color spaces, graph inputs and
> reuse, hard regions and primitive units, safe mappings, source geometry,
> blur/morphology ordering, target effects, `<use>`, and `viewBox`.
> Invalid operation states and Chromium's 257-coefficient construction limit
> produce the browser's transparent result rather than an unfiltered fallback.
> Chromium ignores `kernelUnitLength` on this primitive; the drop is celled,
> while that attribute row stays open for its lighting applicability. General
> affine mappings, paint-server source images, and a divisor whose reciprocal
> exceeds finite resolved arithmetic refuse by three stable names before paint.
> Forty exact convolution cells and one blur-edge drop cell move the complete
> gate to 741. Removing the required kernel reversal makes eleven cells fail,
> up to 2,814 pixels and maximum channel delta 250; restoration returns the
> gate to green. The shared graph, region, interpolation, filter-resource, and
> dynamics rows remain open.
- [x] `<feDiffuseLighting>`
- [x] `<feDisplacementMap>`
- [x] `<feDistantLight>`
- [x] `<feDropShadow>`
- [x] `<feFlood>`
- [x] `<feFuncA>`
- [x] `<feFuncB>`
- [x] `<feFuncG>`
- [x] `<feFuncR>`

> **2026-08-25 close:** component transfer carries the complete static
> direct-child vocabulary for all four channels: missing channels are
> identity, later same-channel children win, and `identity | table |
> discrete | linear | gamma` resolve through exact byte lookup tables. The
> committed Chromium evidence covers straight RGBA, alpha creation/removal,
> both filter color spaces, graph inputs, regions and units, safe transforms,
> shapes, stroke, `<use>`, and neighboring filter operations. Paint-server
> sources and the unsafe transform envelope remain named backend-precision
> refusals; the generic same-scope clip-plus-opacity boundary is likewise
> quarantined before paint. Transfer-function animation remains a separate
> open axis.
- [ ] `<feGaussianBlur>`
- [ ] `<feImage>`
- [x] `<feMerge>`
- [x] `<feMergeNode>`
- [x] `<feMorphology>`

> **2026-08-26 close:** `feMorphology` carries the complete static
> case-sensitive `erode | dilate` operation and SVG
> `<number-optional-number>` radius grammar. Missing and invalid operation
> text selects `erode`; missing and invalid radius text selects zero; one
> number supplies both axes; and negative members clamp independently to
> zero, so the other axis remains active. Chromium-baked evidence covers
> mapped half-step rounding, non-uniform `viewBox` and object-box units,
> SourceAlpha and generated inputs, result reuse, hard regions, both filter
> color spaces, premultiplied channel extrema, paths, strokes, rounded
> rectangles, `<use>`, safe mappings, target effects, and ordering with the
> admitted filter family. General affine mappings, paint-server source images,
> and active filled-circle/ellipse sources refuse by three stable precision
> names before paint; the last boundary leaves the older fill-only ellipse
> issue to gridaco/nothing#88. Thirty-seven exact cells move the complete gate
> to 609 cells, and swapping erosion with dilation makes thirty-five of those
> cells fail loudly. The shared `operator`, `radius`, graph, region, color,
> filter-resource, and dynamics rows remain open for their wider
> applicability. The first full-workspace hosted-x86 run contradicted the
> ARM-local result in nine active sRGB morphology cells: 1,633 pixels differed
> in total, all by one channel level. They shared the final filter-layer
> restore, where the pinned backend's low-precision division differs by CPU
> family. An active-sRGB-scoped exact byte-domain restore clears the class;
> zero radius and later color-space conversion retain their prior paths. The
> complete 609-cell gate is exact on ARM and hosted x86 without tolerance.
- [ ] `<feOffset>`
- [x] `<fePointLight>`
- [ ] `<feSpecularLighting>`
- [x] `<feSpotLight>`

> **2026-08-27 close/split:** `feDiffuseLighting` reads one input alpha field
> and closes with all three direct light kinds. The first recognized direct
> light child wins; non-light children are skipped, nested lights do not
> participate, and no light produces transparent black. Exact cells cover
> distant, point, and spot illumination; opaque output alpha; signed surface
> height; object-box x/y/normalized-diagonal-z mapping; both filter color
> spaces; graph inputs; hard regions; `<use>`, `viewBox`, stroke and gradient
> alpha; target effects; safe transforms; and neighboring filter operations.
> General affine mappings and one narrow `feComposite` foreground placement
> refuse by stable precision names. Seventy-one exact cells move the complete
> gate to 812. Halving the diffuse coefficient makes sixty-one of them fail,
> up to all 4,096 pixels and maximum channel delta 128; restoration returns
> the gate to green. `feSpecularLighting` remains open behind the advanced
> transactional primitive witness.
- [ ] `<feTile>`
- [x] `<feTurbulence>`

> **2026-08-26 close:** `feTurbulence` carries both static procedural-noise
> formulas, the complete five-parameter attribute vocabulary, generated-source
> regions, both filter color spaces, graph reuse, safe mappings, `<use>`, and
> `viewBox`. `feDisplacementMap` carries two ordered images, signed scale, all
> four non-premultiplied channel selectors, hard regions and object-box units,
> color conversion, source/generated/procedural maps, source shapes, opacity,
> safe mappings, `<use>`, and `viewBox`. A user-space procedural filter may
> paint even when its target contributes a fully transparent source; an
> object-box filter region on the same zero-area target paints nothing.
> Ninety-one exact Chromium cells move the complete gate to 700. General
> affine mappings for both primitives and geometric clipping for displacement
> refuse by three stable precision names before paint. The shared `type`, `in`,
> `in2`, `result`, region, interpolation, filter-resource, and dynamics rows
> remain open for their wider applicability. Swapping the two noise formulas
> and red/alpha displacement selection made fifty-five new cells fail, up to
> all 4,096 pixels and maximum channel delta 202; restoration returned the
> complete gate to green. A review-triggered color-space/operation matrix found
> that procedural images must remain floating through blend arithmetic, while
> active sRGB morphology materializes a direct procedural image. Restoring the
> old policy makes five dedicated cells fail at up to 2,365 pixels and maximum
> channel delta 6. The first hosted-x86 run found 294 one-code-value pixels
> across twenty-two displacement/procedural cells. Its first repair cleared all
> eighteen displacement failures; the second hosted run left 729 delta-1
> pixels across four procedural cells, including 726 in the blend control.
> Pinned Skia source and a four-atlas, sixty-four-mode Chromium replay then
> separated direct sRGB byte-domain blend products from promoted floating
> products and made every atlas exact. Six committed difference/exclusion
> controls guard both routes: forcing floating arithmetic breaks the two direct
> controls by 3,497 and 3,532 pixels, while forcing byte arithmetic breaks the
> four promoted controls by 3,287–3,697 pixels. A further thirty-four-source
> operation-chain matrix found that an sRGB blend result materializes before a
> later blend; carrying the earlier floating state silently changed 3,468 and
> 3,700 pixels. Two committed chain controls now guard that transition.
> Explicit procedural mode arithmetic and composed-result half-up quantization
> kept all 700 ARM cells exact. The third hosted-x86 run cleared the 726-pixel
> blend control and left three singleton delta-1 pixels: one each in the
> default-color, linear-color, and stitched procedural controls. Pinned Skia
> source located that final split in process startup: no caller initialized the
> runtime-selected raster pipeline, so hosted x86 retained baseline non-fused
> Perlin arithmetic while ARM used its fused NEON path. Initializing Skia before
> drawlist replay selects x86 AVX2's fused path as well. The fourth hosted-x86
> gate and the ARM gate are byte-exact across all 700 cells, with no tolerance.
- [ ] `<filter>`

> **2026-08-25 split:** the static filter graph carries safe-kernel
> `feGaussianBlur` operations over `SourceGraphic`, `SourceAlpha`, a prior
> result, or a resolved result name. It includes same-document first-id lookup,
> quoted and unquoted forms of a single URL token,
> both coordinate systems, hard effect and primitive regions, both filter
> color spaces, transforms, `<use>`, stroke, nesting, and the established
> filter-before-mask-before-opacity-before-clip order. Both element rows stay
> open: `<filter>` still has the rest of the primitive family, inheritance,
> multi-operation lists, host, and dynamics surface; `<feGaussianBlur>` still
> has valid empty primitive results, inherited raw-syntax gaps, animation, and
> a measured small-kernel backend precision boundary. Current Chromium
> drops every `edgeMode` spelling on this primitive. The later convolution rung
> commits that drop and closes the shared attribute row; it does not close the
> blur element's other remainders.
> **2026-08-25 close/split:** `feFlood`, `feComposite`, `feMerge`, and
> `feMergeNode` now carry the complete static primitive behavior for their
> rows: zero-, two-, and ordered N-input graph nodes; all seven composite
> operators; arithmetic coefficients; input/result routing; hard primitive
> regions; color-space placement; and the crisp compositional shadow graph.
> `feOffset` carries integer displacement, both unit systems, signed values,
> regions, and graph routing, but stays open. Valid fractional displacements
> differ at 48 pixels / maximum delta 128, and every sampled graph combining
> blur with offset differs at a second backend boundary; all such graphs
> conservatively refuse by stable name. Integer source offsets that target
> mapping turns fractional differ by 12–97 pixels, up to maximum delta 122;
> that mapped class has its own stable refusal too (measured, not celled). The
> earlier depth diagnosis is withdrawn: three safe-sigma blurs are
> exact, directly and through identity merges. Sampled effective sigmas from
> `.5` through `1.875` differ while `.25` and `2` are exact; the patrol
> conservatively refuses the open interval between those exact endpoints
> after target mapping (measured, not celled). It keeps `<feGaussianBlur>`
> open. A final opacity-normalization audit found one more silent class before
> close: raw `f32` parse-then-divide selected the lower neighbour for
> `57.384267578125007%`, changing all 4,096 amplified pixels at maximum delta
> 16. The direct decoder now keeps the CSS token's divide-then-narrow order,
> and one exact cell distinguishes the route. Sixty exact cells carry the
> shadow-graph rung. One additional review cell proves that a zero-sigma blur
> still applies its explicit primitive region; bypassing that crop changes
> 1,160 pixels at maximum delta 218. Hosted x86 verification also exposed seven
> composite/merge departures of one code value. Keeping generated-source byte
> rounding distinct from source-image floating coverage fixes six. The seventh
> is a one-input merge, so it has no internal composition stage on which that
> rule can run. The final layer restore now makes the same distinction:
> generated-only results use exact byte-domain SrcOver, while source-derived
> coverage stays floating. Together those boundaries restore exact output on
> both processor families without tolerance.
>
> **2026-08-25 close/split:** `<feDropShadow>` now carries its complete static
> primitive behavior through one native, checked, one-input operation. Missing
> `dx`, `dy`, and `stdDeviation` use `2`; the measured number-list grammar,
> independent negative-axis clamp, source and result routing, both primitive
> unit systems, hard regions, direct flood values, admitted sRGB placement,
> transforms, `viewBox`, `<use>`, stroke, groups, target opacity, clips, and
> neighboring admitted graph operations are covered by twenty-eight exact
> Chromium cells. A default-linear endpoint-color cell also consumes an earlier
> blur. The native operation includes its source foreground and is not rewritten
> into the separately guarded blur-plus-offset graph. Hosted processor-family
> verification first found all twenty-eight cells departing through the
> backend's direct helper, by as much as eight code values. Making the shadow's
> internal byte-domain compositions exact narrowed that to twenty-five
> source-derived sRGB cells, all at one code value; replacing the internal
> colorization and changing offset sampling left that exact set unchanged, and
> a zero-blur member was still in it. The remaining operation was the filtered
> layer's restore onto its backdrop. Exact byte-domain restore for sRGB native-
> shadow descendants makes both processor families exact without tolerance;
> applying that rule to every source-derived filter instead changes three
> unrelated floating-path cells, so color-space conversion clears it and the
> default-linear endpoint stays on the floating route. This is painter policy:
> the resolved contract remains one native operation. Four new refusal rows name
> native-shadow range, transform, source-layer, and linearRGB color-conversion
> precision boundaries; the shared small-kernel and flood cascade/value patrols
> also apply. Those independently registered
> boundaries leave `dx`, `dy`, `stdDeviation`, `flood-color`, `flood-opacity`,
> `color-interpolation-filters`, `filter`, and `<filter>` open for their wider
> applicability or value surface. Only the element row closes. The corpus is
> 475 Chromium-baked cells plus 10 sampled frames; the refusal register has 128
> rows.
>
> **2026-08-25 close/split:** `<feColorMatrix>` now carries its complete static
> primitive behavior as one checked one-input, non-premultiplied RGBA matrix.
> Missing and invalid `type` use `matrix`; all four case-sensitive members
> (`matrix`, `saturate`, `hueRotate`, `luminanceToAlpha`) are covered. The
> complete measured SVG number-list grammar, exact value counts and
> pass-through fallbacks, unclamped saturation, Blink-ordered large-angle hue
> arithmetic, ignored luminance `values`, channel crossing, alpha scaling and
> creation, output clamping, source/result routing, generated input, both color
> spaces, safe transforms, target opacity and clips are carried by twenty-seven
> exact Chromium cells. A fresh direct-shape probe corrected the earlier enum
> reading before close: wrong-case and surrounding-whitespace spellings are
> invalid and therefore select the default `matrix` behavior; surrounding
> whitespace does not make `hueRotate` valid. Three new refusal rows quarantine
> the measured source-layer, non-quarter-transform, and blur/shadow-composition
> precision boundaries. Their conservative safe envelope over-refuses some
> exact sources rather than releasing wrong edge pixels. The generic `type`,
> `values`, `in`, `result`, region, `color-interpolation-filters`, `filter`, and
> `<filter>` rows remain open for their wider applicability, cascade, resource,
> or dynamics surface. Only the element row closes. The corpus is 502
> Chromium-baked cells plus 10 sampled frames; the refusal register has 131
> rows.

- [ ] `<foreignObject>`
- [x] `<g>`
- [ ] `<image>`
- [x] `<line>`
- [x] `<linearGradient>`
- [ ] `<marker>`

> **2026-08-28 split:** same-document static vertex markers now paint on
> `<line>`, `<path>`, `<polyline>`, and `<polygon>`. The committed matrix covers
> authored path topology and tangents, all three positions, inheritance,
> reference lookup, marker units and viewport mapping, hard viewport clips,
> context solids, `<use>` clients, transforms, stroke geometry, and client
> opacity/clip/mask/filter ordering. The element stays open for the wider
> marker-source program, inherited rendering declarations on the resource
> root, dynamics, external resource loading, and the full resource-attribute/
> cascade audit. The root-inheritance boundary is a measured named refusal.
> A second law audit found and repaired the no-marker opacity split: a missing
> id, wrong-kind target, or unselected marker kind behaves like `none`, while
> a selected real marker keeps combined opacity composition even when its
> viewport or source paints nothing. Five committed cells guard both sides.

- [ ] `<mask>`

> **2026-08-24 split:** one isolated alpha/luminance source image, both
> coordinate systems, hard regions, admitted graphics children, transforms,
> gradients, clips, `<use>`, nesting, and target opacity now render. The
> element stays open because valid nested cycles and source children whose own
> element rows remain open still refuse transactionally; the root host-layer
> and external-resource routes remain separate boundaries. An unrepresented
> inline declaration on the resource also refuses before its inherited effect
> can change a source descendant silently.

- [ ] `<metadata>`
- [ ] `<mpath>`
- [x] `<path>`
- [ ] `<pattern>`

> **2026-08-27 split:** same-document patterns now resolve per consuming fill
> or stroke into a bounded, source-neutral repeating vector program. Both unit
> systems, independent clients, template chains, `viewBox` mapping, cascade,
> transforms, `<use>`, effects around the target, nested repetition, and the
> invalid-reference-fallback versus valid-empty distinction are carried by 62
> exact Chromium cells. The element stays open: external template facts,
> unsupported source descendants, curved
> source coverage, isolated source effects, mixed nested
> composition, used-length saturation, fractional tile sampling, and general
> affine mapping refuse by stable name at measured pixel boundaries. A ninth
> distinct nested program now refuses before source compilation begins. Shared
> `x`/`y`/`width`/`height`, `href`, `viewBox`, CSS-token/value-type, resource, and
> dynamics rows remain independently open.
>
> **2026-08-27 composition split:** 62 further exact Chromium cells admit a
> pattern selected through all four `fill`/`stroke` ×
> `context-fill`/`context-stroke` crossings, filters inside the resolved tile
> program, and pattern paint as a filter source in the measured direct
> sharp-rectangle profile. The element remains open. A source-derived filter
> over curved, rounded, multi-draw, or otherwise wider pattern-painted target
> geometry now refuses at its own measured filtered-pattern coverage boundary;
> every P1 source-coverage/effect/nesting boundary above also remains. External
> I/O, unsupported source descendants, and pattern dynamics are unchanged.
> No checklist row closes in this composition rung.
>
> **2026-08-28 exact-time split:** a top-level rectangle may now move through
> the admitted `x` animation while carrying a templated pattern, a filter
> inside that pattern, and a source-derived filter around the client. Base and
> exact samples at 0, 0.25, 1, 2, and 3 seconds are committed Chromium oracle
> frames. Pattern-source and tile-geometry dynamics remain outside the slice.
> Fractional X and Y tile phase is a content-dependent picture-shader boundary
> and now refuses by stable name; measured witnesses differ by 96–576 pixels
> at maximum channel delta 1. Animation endpoint numbers also gained stable
> SVG-syntax and Chromium-normalization patrols after measured silent
> divergences. Neither `<pattern>` nor `<animate>` closes, and no other
> checklist row changes.

- [x] `<polygon>`
- [x] `<polyline>`
- [x] `<radialGradient>`
- [x] `<rect>`
- [ ] `<script>`
- [ ] `<set>`
- [x] `<stop>`
- [ ] `<style>`
- [x] `<svg>`

> **2026-09-05 close/split:** the outer SVG root and a direct static non-root
> `<svg>` now carry the element's viewport-establishing role. Twenty-eight new
> exact Chromium cells cover omitted `x`/`y`, omitted and explicit-`auto`
> 100% extents, zero/negative no-paint extents, signed placement, the complete
> admitted `viewBox`/`preserveAspectRatio` mapping, non-commuting parent/own/
> placement/content transforms, and nearest-viewport axis/diagonal percentage
> bases through geometry, stroke, gradients, patterns, clips, masks, filters,
> markers, and `<use>`. Nested levels, a viewport inside an ordinary referenced
> group, visibility restoration, and both source entries are exact. Non-root
> overflow gets its scoped UA `hidden` default through the one Stylo cascade;
> one- or two-value presentation, inline, and stylesheet values can open or
> clip it, and its
> fractional rectangle uses ordinary antialiased clip coverage. The measured
> spatial split is descendant effects → viewport clip → the viewport element's
> own filter; the already-established same-element filter/mask/opacity/
> `clip-path` order remains outside that source clip.
>
> The old blanket nested-element refusal graduates, moving the corpus from
> 1,051 to 1,079 primitive cells plus the unchanged 16 sampled frames and the
> named register moves from 223 to 226 rows. A new direct
> `<use>`-to-`<svg>` patrol replaces the graduated row after measurement
> exposed a 2,880-pixel silent instance-sizing error; three further rows keep
> nested viewports from silently widening the independently open pattern,
> mask, and marker source programs. Replacing the child `viewBox` bases with
> the parent bases made ten new cells fail by 15–800 pixels, up to maximum
> channel delta 233; restoration returned the complete gate to byte-exact
> green. Replacing the two-value Stylo shorthand parse with the former
> longhand parse also made its dedicated cell fail by 768 pixels at delta 233;
> restoration regated green. No tolerance was added. Shared geometry token, value-type,
> precision/range, CSS sizing, root-host sizing, and animation gaps keep
> `x`/`y`/`width`/`height`, `viewBox`, and `overflow` open. A `<use>` whose
> referenced root is `<svg>` or `<symbol>` is the separate instance-viewport
> contract and keeps those element rows independent; the HTML `<svg>` row
> likewise stays open for host layout.
- [ ] `<switch>`
- [ ] `<symbol>`
- [ ] `<text>`
- [ ] `<textPath>`
- [x] `<title>`
- [ ] `<tspan>`
- [ ] `<use>`
- [ ] `<view>`

> **2026-08-31 text safety split:** the existing single-run `<text>` proving
> profile is now fenced at its authored size source and final device mapping.
> Three new exact Ahem cells bring the separate text suite to nine: one crosses
> direct/inline/stylesheet/inherited size ingress, one crosses integer
> root/text/group/`<use>` translations, and one proves that composed transform
> cancellation is judged by the final CTM. `<tspan>`, multiple runs, broader
> shaping, positioning, font selection, and text layout remain outside the
> profile, so the `<text>` row stays open.

> **2026-09-01 real-font geometry checkpoint:** Rung B now has one committed
> Allerta artifact witness. Chromium's SVG text-query APIs grade total and
> per-character advance, start/end, logical extent, baseline, rotation, and
> middle-anchor placement by exact number; glyph ids, clusters, units-per-em,
> and outline ink are separately pinned to the exact font bytes because the
> browser APIs do not expose them. A 1000px control proves the browser's 1/64
> horizontal enclosure and integral vertical-metric projection would change
> the artifact, so strict refuses that class while best effort skips the text
> node and records the same stable degradation;
> the named register moves from 206 to 207. Real-font pixels make no Chromium
> claim, wider shaping remains open, and no element row ticks.

> **2026-09-01 cluster-mapping checkpoint:** T3 now states every admitted
> shaping cluster as one source scalar, one UTF-16 addressable character, and
> one glyph. A second exact Allerta witness proves default pair positioning:
> `ff` advances 2330/2355 for a total 4685, while the feature-disabled probe
> is 2355/2355 and 4710 (measured, not celled except for the default witness).
> PT Serif `fi` exposes the split that remains outside the profile: shaping
> produces one 3000-unit ligature glyph, while Chromium exposes two
> 1500-unit character segments. Strict now refuses that many-to-one class;
> best effort compiles, skips the text node, and records the same stable
> degradation instead of painting with an unstated source map;
> the named register moves from 207 to 208. Ligatures, decompositions,
> internal caret stops, combining marks, wider repertoire, and authored font
> features remain open. The checkpoint closes no CSS, SVG element, or SVG
> presentation row.

> **2026-09-01 precomposed-Latin checkpoint:** T3b advances the text oracle
> to v2 and admits exactly 53 precomposed Latin-1 letters: U+00C0–00C5,
> U+00C7–00CF, U+00D1–00D6, U+00D9–00DD, U+00E0–00E5, U+00E7–00EF,
> U+00F1–00F6, U+00F9–00FD, and U+00FF. Each has a canonical decomposition
> to one ASCII Latin base plus one combining mark; neighboring Latin-1
> letters without that decomposition remain outside the admit-list. One
> exact Allerta geometry witness carries every member between ASCII sentinels
> and makes the source-coordinate split load-bearing: 108 UTF-8 bytes map to
> 55 UTF-16 units, with Chromium and the artifact agreeing on all 55
> character cells and total advance 171785. Chromium paints precomposed `é`
> and decomposed `e` + U+0301 identically but exposes three versus four
> addressable characters in the `A…Z` probe (measured, not celled). The
> decomposed spelling therefore remains a registered source-repertoire refusal
> rather than being normalized;
> the named register moves from 208 to 209. Combining marks, offsets,
> non-decomposable Latin letters, wider Unicode, internal carets, and every
> complete font/text grammar remain open. No CSS, SVG element, or SVG
> presentation row ticks.

> **2026-09-02 combining-cluster checkpoint:** T3c advances the text oracle
> to v3 and admits U+0301/U+030B only as one mark immediately after an ASCII
> Latin letter. One Allerta witness proves the composed-glyph branch while
> preserving separate source scalars and shared Chromium character geometry;
> two Bungee witnesses prove a separate zero-advance mark glyph with x offset
> -369 and, for U+030B, local y offset -7. The artifact now records source
> scalar ranges and placed-glyph offsets, and derives tight bounds from the
> same curve stream painting consumes. Leading, repeated, non-letter-attached,
> missing-glyph, and unlisted-mark routes refuse by three bounded rows. The
> real-font geometry estate moves from three to six witnesses and the named
> register from 209 to 211. General combining text, ligature carets, fallback,
> wider Unicode/shaping controls, multiple runs, and the complete `<text>`
> grammar remain open. No CSS, SVG element, or SVG presentation row ticks.

> **2026-09-03 paint-only source-run checkpoint:** T4a admits flat direct
> `<tspan>` children only when they preserve one resolved face, size,
> position, direction, and effect envelope and partition the source by opaque
> solid fill. Whitespace collapses once across the subtree, the complete
> string shapes once, and the parent anchor applies once; opaque source-run
> tags then project the shaped glyphs to ordinary painted paths. The seventh
> exact geometry witness keeps Allerta `ff` at Chromium's 2330/2355 advances
> and 4685 total across a paint boundary; independent shaping would total
> 4710. One new exact Ahem cell makes child paint, global whitespace, and
> one-anchor behavior visible. Position resets/lists, shaping-style changes,
> opacity/effects and wider paint, and nested child content remain four
> focused stable refusals, moving the named register from 211 to 214. The
> text estate is now ten Ahem cells plus seven exact geometry witnesses (five
> Allerta and two Bungee). The complete `<text>` and `<tspan>` grammars remain
> open, so no CSS, SVG element, or SVG presentation row ticks.

> **2026-09-03 positioned-chunk checkpoint:** T4b admits complete unitless SVG
> number lists on flat direct `<tspan>` `x`/`y`/`dx`/`dy` attributes inside the
> existing integral text-geometry domain. Every consumed `x` or `y` starts an
> independently shaped and independently anchored chunk; `dx` and `dy` move
> typographic characters without splitting shaping, and a relative value on
> the admitted combining scalar carries to the next character. The exact
> Allerta witness reports total advance 13585, breaks the first `ff` pair to
> 2355 at the absolute boundary, preserves 2330/2355 inside the second chunk,
> and places the later characters at Chromium's exact 5000, 8330, 10685, and
> 15005 starts. One Ahem cell crosses per-chunk middle anchoring, omitted and
> multiple list members, both relative axes, paint ownership, integer
> transforms, canonical whitespace, and a `<use>` instance. Repeated absolute
> values, excess members, negative positions, a y-only chunk, and the
> percentage axis bases were also measured in Chromium, not celled.
> Length/percentage/function values, malformed lists, fractional geometry,
> discarded-whitespace indexing, an absolute reset inside a combining
> cluster, parent position lists, `rotate`, and `textLength` remain named
> refusals. The text estate is now eleven exact Ahem cells plus eight exact
> geometry witnesses (six Allerta and two Bungee), and three added focused
> rows move the named register from 214 to 217. Removing first-character `dx`
> consumption made `just gate` fail the Ahem oracle by 550 exact pixels before
> restoration. The full `<text>`, `<tspan>`, and four presentation-attribute
> grammars remain open, so no row ticks.

> **2026-09-03 ordered-family checkpoint:** T5a advances the oracle to
> `textlayout-v5` and carries the complete computed family order into one
> declared-resource selection. An absent named family continues; the first
> unique named match wins by request order, under exact or measured Unicode 17
> BMP simple-fold comparison. Quoted names remain names, while an unquoted
> generic is a policy boundary. The new exact cell runs ten Ahem-selecting
> branches under opposing Bungee-then-Ahem environment order and covers
> presentation, inline CSS, stylesheet, inheritance, `unset`, case, quoting,
> CSS escape, missing-name fallthrough, and a later inert generic. Its
> all-Ahem control is Chromium-exact; direct Ahem/Bungee controls differ by
> 783 pixels at maximum delta 238 (measured controls, not additional cells).
> Three stable rows guard reached generic mapping, same-name ambiguity, and
> the rule that a missing glyph never retries the list. The exact text estate
> is now twelve cells, the eight exact-number geometry witnesses are unchanged,
> and the refusal register moves from 217 to 220. Truncating the computed list
> to one candidate made `just gate` fail this new cell before restoration.
> Generic mapping, descriptor selection, synthesis, cluster fallback, and the
> complete `<text>` and `font-family` grammars remain open; no row ticks.

> **2026-09-04 cluster-fallback checkpoint:** T6 advances the oracle to
> `textlayout-v8`. The first available face keeps the run's vertical metrics;
> each complete cluster may select a later declared family, and adjacent
> clusters using the same exact resource shape together. The artifact records
> face runs and per-glyph face identity until every outline lowers to an
> ordinary path; no text or font fact crosses the resolved frame. The new
> exact cell covers canonical composition, precomposed and decomposed
> fallback, paint-only `<tspan>` ownership, positioned chunks, transforms, and
> `<use>`. The text estate moves to fifteen exact cells plus eight geometry
> witnesses, and graduating the old family-fallback patrol moves the named
> register from 224 to 223. Generic/system fallback, partial-cluster splitting,
> synthesis, wider text content and shaping controls, and dynamic resources
> remain open, so `<text>` and `<tspan>` stay unchecked.


### SVG presentation attributes

- [ ] `alignment-baseline`
- [ ] `baseline-shift`
- [ ] `clip`
- [ ] `clip-path`
- [ ] `clip-rule`

> **2026-08-24 split:** the `clip-path` presentation hint carries computed
> `none` and same-document `url(#…)` through the one cascade on admitted
> non-root SVG targets. Eight Chromium cells cover CSS ingress and precedence,
> first-id lookup, invalid references, geometric unions, inherited fill rules,
> both clip coordinate systems, transforms, `viewBox`, groups, `<use>`, stroke
> boxes, resource chains, and opacity ordering. Its basic-shape, geometry-box,
> root, external/cyclic, animation, and raster-mask branches remain registered
> refusals, so the row stays open. The direct inherited `clip-rule` route
> admits `nonzero`/`evenodd` and CSS-wide behavior, but valid comments, escapes,
> and `var()` still need the unavailable cascade longhand and refuse by name;
> that row also stays open.

- [ ] `color`
- [ ] `color-interpolation`
- [ ] `color-interpolation-filters`
- [ ] `cursor`
- [ ] `cx`
- [ ] `cy`

> **2026-08-22 split:** five Chromium-baked cells now cover the admitted
> `cx`/`cy`/`r` number/percentage route on `<circle>` and `<ellipse>`, including
> defaults, negative centers, invalid/zero radius, axis and normalized-diagonal
> bases, `viewBox`, `<use>`, transforms, and stroke. The three rows remain open:
> valid authored decimals can lose Chromium rounding provenance in the raw f32
> route, finite sources can cross the unimplemented Chromium used-range split,
> CSS comments in otherwise numeric values still refuse, and the registered
> guards name all of those gaps before a non-finite frame or silent backend
> drop. Unit values, CSS math, `var()`, and
> CSS-wide keywords retain their own unchecked value-type rows.

- [x] `d`

> **2026-08-23 close:** the complete `none | <path-data>` attribute grammar is
> Chromium-baked. Erroneous data now retains every complete segment before the
> error, including completed implicit repeats, while an error before a complete
> leading moveto is the correct empty geometry. Two source-number witnesses pin
> Blink's ordered float evaluation in both rounding directions; the same repair
> is independently celled for the shared polygon/polyline scanner. Extreme
> finite construction follows the browser's split between an invalid whole
> path and an arc that appends no segment while preserving the prior prefix.
> Seven new exact cells carry those branches; the three former path-data refusal
> rows graduate. The CSS `d` property twin stays open under the split above.

- [ ] `direction`
- [ ] `display`
- [ ] `dominant-baseline`
- [x] `fill`
- [x] `fill-opacity`
- [x] `fill-rule`
- [ ] `filter`

> **2026-08-25 split:** the direct presentation attribute carries `none`,
> CSS-wide reset values, and one same-document URL token with quoted or
> unquoted content on admitted non-root SVG targets. Committed cells cover
> comments around the URL, first-id lookup,
> missing/wrong/malformed-reference fallback, groups, `<use>`, transforms,
> stroke, clip/mask/opacity ordering, and nesting. The row stays open for
> filter functions and lists, `var()`, inheritance, CSS precedence, root and
> external host routes, resource `href`, the measured small-kernel boundary,
> and the remaining primitives. The direct inherited
> `color-interpolation-filters` reader
> carries `linearRGB`, `sRGB`, `auto`, reset behavior, and inheritance for the
> admitted blur graph; CSS ingress, comments, escapes, and `var()` remain
> named gaps, and that row stays open too.

- [ ] `flood-color`
- [ ] `flood-opacity`

> **2026-08-25 split:** direct attributes on `feFlood` now carry initial
> black/one, admitted sRGB colors and `currentColor`, number/percentage
> opacity with clamping, reset and invalid fallbacks, separate color-alpha ×
> opacity multiplication, non-inheritance, and hard primitive regions. Both
> rows stay open for explicit inheritance, unavailable CSS ingress, and the
> independently listed wider color/math/custom-property value families; the
> native `feDropShadow` route reuses the admitted direct subset and the same
> named patrols.

- [ ] `font-family`
- [ ] `font-size`
- [ ] `font-size-adjust`
- [ ] `font-stretch`
- [ ] `font-style`
- [ ] `font-variant`
- [ ] `font-weight`

> **2026-08-31 text safety split:** direct SVG `font-size` admits only the
> proved finite non-negative unitless/`px` source profile described above; an
> exact `inherit`/`unset` may select the same profile from an ancestor. An
> authored `5119px` formerly became `5120px` in pinned Stylo and changed 149
> Chromium pixels at maximum channel delta 255 while passing the old local
> multiple-of-five check. Viewport/container/font-metric bases and hidden
> source spellings exposed further silent differences. A quoted CSS comment
> opener later reproduced the 149-pixel alias, and inherited `text-anchor`
> silently selected `start` instead of Chromium's `end`, changing 1,400 pixels
> at delta 255. Nine new refusal rows quarantine those classes, final
> non-integer/non-identity CTMs, inherited anchor, and unconsumed text CSS in
> both admissions. The register moves from 197 to 206;
> the primitive corpus remains 1,051 cells plus 16 sampled frames, and the
> separate text suite moves from six to nine exact cells. The full SVG
> presentation-attribute grammar remains open, so no font/text row ticks.

> **2026-09-01 real-font geometry checkpoint:** the new one-witness numeric
> gate validates one exact face/run only. It adds no family selection,
> fallback, style/weight/stretch, wider `font-size` source grammar, or font
> property admission. The Ahem pixel suite remains nine exact cells, the
> separate Allerta geometry suite has one exact-number witness, and every
> broad font row stays open.

> **2026-09-03 family-list split:** the SVG presentation hint and its CSS
> declaration twin now feed one computed ordered list into the same T5a
> selection contract. The admitted named-family slice is exact-celled across
> both ingresses. Generic policy, same-family face descriptors, synthesis, and
> missing-glyph fallback remain outside it, so the presentation-attribute
> `font-family` row stays open independently from its CSS-property twin.

> **2026-09-03 exact-face split:** the three presentation attributes now enter
> below author CSS through the same Stylo longhands as their property twins.
> Direct, overridden, inherited, keyword/numeric, relative-weight, and exact
> full-tuple branches are Chromium-celled. Authored fractional weight, oblique
> angle, arbitrary stretch percentage, and a reached family without an exact
> tuple refuse by stable name in both admissions; nearest-face matching and
> synthesis remain outside the producer contract. The text estate moves to
> thirteen exact cells and the refusal register to 224 rows. Because those
> valid grammar and policy branches remain, the SVG `font-weight`,
> `font-style`, and `font-stretch` rows stay unchecked separately from the CSS
> rows.

> **2026-09-04 static-nearest-face split:** the first reached named family now
> applies Chromium's measured static stretch, then style, then weight search.
> A sixteen-branch cell covers both stretch directions, all three weight
> regions, axis precedence, style fallback, cascade ingresses, inheritance,
> and the reached-family boundary. Every branch selects the independently
> pinned Ahem control. A winning-tuple tie still refuses because the host
> manifest has no stylesheet source-order fact. A selected face requiring
> synthetic weight, style, or both refuses before shaping: the shared outline
> path has no platform-invariant realization, and a backend font flag would
> violate the low text join. The exact text estate moves to fourteen cells;
> the former exact-miss patrol narrows to synthesis-required, so the named
> register remains 224 rows. Fractional weights, arbitrary stretch values,
> oblique angles, descriptor ranges, synthesis, and variation remain open;
> none of the six font descriptor rows ticks.

> **2026-09-04 cluster-fallback split:** the presentation hint and its CSS
> declaration twin now carry the same ordered named-family list into
> per-complete-cluster fallback. Whole-cluster shaping distinguishes canonical
> composition from a real miss; each later family repeats the static face
> match, and the first available face remains the primary metrics face. The
> exact cell crosses direct, inline, inherited, and `unset` ingress. A reached
> generic, installed/system fallback, synthesis, partial-cluster splitting,
> wider family grammar, and dynamic loading remain named boundaries. The SVG
> `font-family` row therefore stays open independently from its CSS twin.

- [ ] `glyph-orientation-horizontal`
- [ ] `glyph-orientation-vertical`
- [ ] `height`
- [ ] `image-rendering`
- [ ] `letter-spacing`
- [ ] `lighting-color`

> **2026-08-27 split:** direct `lighting-color` on admitted diffuse lighting
> carries initial white, the admitted sRGB color subset, `currentColor`, reset
> and invalid fallback, non-inheritance, and Chromium's rule that light-color
> alpha is ignored. Missing filter interpolation is linearRGB and explicit
> sRGB remains distinct. Explicit inheritance, CSS ingress, `var()`, and wider
> color functions refuse by four stable names under their independently
> listed rows. The presentation-attribute row also applies to the still-open
> specular primitive, so it does not tick; its CSS property twin is absent at
> the pinned cascade and stays separately open.
- [ ] `marker-end`
- [ ] `marker-mid`
- [ ] `marker-start`

> **2026-08-28 split:** the three direct inherited attributes carry
> same-document `url(#…) | none` on the four applicable shape elements.
> First-id lookup, missing/wrong/malformed fallback, quoted/escaped URLs,
> placement on authored path vertices, `<use>` instances, transforms, stroke,
> and client effects are Chromium-baked. Missing/wrong targets and an
> unselected marker kind are distinguished from a selected empty or
> zero-viewport resource at the client-opacity seam. External URLs, CSS
> ingress, nested
> markers, wider marker-source composition, and dynamics refuse by stable
> marker names, so all three attribute rows remain open.

- [ ] `mask`
- [x] `mask-type`

> **2026-08-24 split:** the `mask` presentation attribute admits `none` and
> one same-document `url(#…)`, including CSS comments, first-id lookup,
> invalid-reference fallback, `<use>`, and nested-mask use. It stays open for
> the full shorthand/multiple-layer grammar, `var()`, root and external
> resource routes, cycles, unsupported source children, and the measured
> target-transform region-precision boundary. `mask-type` closes at its
> complete `luminance | alpha` grammar, including the missing/default value, invalid
> fallback, and reset keywords. Explicit inheritance and `var()` remain named
> refusals under their independently listed CSS-wide/custom-property rows;
> the CSS property twin stays open at the pinned-cascade boundary.
> A valid empty source always hides its target; opaque black hides in luminance
> mode and reveals under `mask-type="alpha"`.

- [ ] `opacity`

> **2026-08-31 close:** the presentation-attribute twin closes independently
> through direct shape, inherited container, `<a>`, and `<use>` routes. Four
> new byte-exact Chromium cells distinguish structural transparent paint
> passes from absent paints, paintless opacity stages from pruned geometry, and
> post-coverage line opacity from stroke opacity in both attribute and CSS
> ingress. Their source mutations move 290–1,120 pixels; restoring the old
> visible-draw proxy makes the gate fail by 294–840 pixels. The complete corpus
> is now 1,051 primitive cells plus 16 sampled frames, and the named refusal
> register has 197 rows. No new tolerance is used.

> **2026-09-13 reopen:** this spelling shares the same isolated-source gap as
> the CSS property above. Fixing the retained examples does not establish
> complete applicability: path, nested and incompletely represented source
> combinations still refuse by `opacity source-extent`. The attribute stays
> open independently; the numeric parser and former line repair are unchanged.

- [ ] `overflow`
- [x] `paint-order`

> **2026-09-05 close:** the direct presentation attribute carries
> `normal | [ fill || stroke || markers ]`, including omitted-member
> completion, token aliases, invalid fallback, inheritance, CSS-wide values,
> all six operation orders, every admitted geometry and resource-source
> route, `<use>`, transforms, paint servers, and client effects. Thirty
> new primitive/HTML cells and one pinned-font fill-only text cell are
> Chromium-gated. Live `var()`, `env()`, `attr()`, and experimental `if()`
> substitutions refuse by exact function name only when ordering can affect
> at least two paint operations. The independently listed `var()`/`env()`/
> `attr()` rows carry those standard-track gaps; `if()` is experimental and
> does not raise this checklist's bar. The CSS-property twin remains open above.
> The complete corpus is now 1,157 primitive cells plus 16 sampled frames,
> the text pixel estate has 16 cells, and the named refusal register has 234
> rows. No tolerance was added.

- [ ] `pointer-events`
- [ ] `r`
- [x] `rx`
- [x] `ry`
- [ ] `shape-rendering`
- [x] `stop-color`
- [x] `stop-opacity`
- [x] `stroke`
- [x] `stroke-dasharray`
- [ ] `stroke-dashoffset`
- [x] `stroke-linecap`
- [x] `stroke-linejoin`
- [x] `stroke-miterlimit`
- [x] `stroke-opacity`
- [ ] `stroke-width`
- [ ] `text-anchor`
- [ ] `text-decoration`
- [ ] `text-overflow`
- [ ] `text-rendering`
- [ ] `transform`
- [ ] `transform-origin`
- [ ] `unicode-bidi`
- [x] `vector-effect`

> **2026-09-05 close/split:** forty-eight exact Chromium cells carry the
> complete standard-track direct-attribute grammar. `none` and missing select
> ordinary local stroking; `non-scaling-stroke` transforms the centerline to
> frame space before applying one nominal circular pen. Whitespace, comments,
> case-insensitive and escaped identifiers, CSS-wide values, explicit
> inheritance, non-inheritance, invalid fallback, applicability, `<use>`, all
> admitted geometry and dash routes, root/nested `viewBox`, general affine
> transforms, paint servers, clips, masks, filters, opacity, marker content,
> and both marker-unit systems are Chromium-baked. Chromium 149 drops the
> at-risk `non-scaling-size`, `non-rotation`, `fixed-position`, combination,
> `viewport`, and `screen` members to the initial result; the drop is celled
> under the gridaco/nothing#77 precedent.
>
> The checked resolved fact is source-neutral stroke construction space.
> Two probe-discovered precision laws are permanent cells: exact-translation
> mappings retain the established local f32 execution order, while singular
> and mathematically invertible mappings whose determinant is zero, non-finite,
> underflows, or overflows in f32 suppress the non-scaling stroke and its
> `markerUnits="strokeWidth"` marker exactly as Blink/Skia do. Replacing the
> feature with ordinary stroking failed forty cells up to delta 255; removing
> the translation route failed its cell by 288 pixels; widening determinant
> classification failed the stroke and marker cells by 120 and 248 pixels.
> Restoration returned all 1,127 primitive cells plus 16 sampled frames to
> green. A final function patrol found that Chromium resolves direct `var()`
> fallback, custom `env()` fallback, typed `attr()`, and `if()` to the live
> member; the former raw parse silently painted `none`, differing by 512
> pixels at delta 255 for each case (measured, not celled). A generic
> function-name patrol now refuses those in both policies. `var()`, `env()`,
> and `attr()` retain their own unchecked function rows. `if()` belongs to
> [CSS Values 5](https://www.w3.org/TR/css-values-5/), which declares itself
> early-exploration draft work, so it does not raise the standard-track bar
> under this checklist's header rule. The CSS property twin above remains
> open. Replacing one broad patrol with four direct-function rows and the
> property row moves the refusal register from 226 to 230. Graphics elements
> outside the admitted slice retain their own
> unchecked element rows; every admitted stroke-bearing geometry route is
> covered here. Hosted review found that the function patrol initially ran
> before proving a drawable stroke: Chromium keeps fill-only and zero-width
> cases exact, while old best effort skipped 1,024 valid pixels at delta 233
> and strict admission refused. The call now follows the no-stroke exits and a
> dedicated cell guards that ordering. The separate marker consumer still
> resolves the attribute when marker scaling is live (measured, not celled).
> No tolerance was added.
- [x] `visibility`
- [ ] `white-space`
- [ ] `width`
- [ ] `word-spacing`
- [ ] `writing-mode`
- [ ] `x`
- [ ] `y`

> **2026-08-22 split:** the existing two rect-percentage basis cells plus
> three new grammar, `<use>`, and transform-plus-stroke cells cover the
> admitted finite number/percentage route for rect `x`/`y`/`width`/`height`,
> including defaults, negative coordinates, invalid non-positive extents,
> root units, `viewBox`, instances, transforms, and stroke. All four rows stay
> open: valid source decimals can lose Chromium rounding provenance, finite
> drawable values cross an unimplemented used-range clamp, and CSS comments
> plus rect `auto` sizes still refuse (measured, not celled); root
> percentage/CSS sizing and applications to unadmitted
> `<image>`/`<pattern>`/`<mask>` elements remain declared gaps. Units, CSS math,
> `var()`, and CSS-wide values retain their own unchecked rows.

> **2026-09-03 text split:** flat direct `<tspan>` x/y now carry complete
> unitless SVG-number lists inside the text rung's finite integral domain.
> Every consumed member starts a shaping and anchor chunk. The shared rows
> stay open for parent text lists, wider length/percentage/value grammar,
> inherited and nested text, and all other listed element applicability.


### SVG attributes

- [x] `amplitude`
- [ ] `aria-activedescendant`
- [ ] `aria-atomic`
- [ ] `aria-autocomplete`
- [ ] `aria-busy`
- [ ] `aria-checked`
- [ ] `aria-colcount`
- [ ] `aria-colindex`
- [ ] `aria-colspan`
- [ ] `aria-controls`
- [ ] `aria-current`
- [ ] `aria-describedby`
- [ ] `aria-details`
- [ ] `aria-disabled`
- [ ] `aria-dropeffect`
- [ ] `aria-errormessage`
- [ ] `aria-expanded`
- [ ] `aria-flowto`
- [ ] `aria-grabbed`
- [ ] `aria-haspopup`
- [ ] `aria-hidden`
- [ ] `aria-invalid`
- [ ] `aria-keyshortcuts`
- [ ] `aria-label`
- [ ] `aria-labelledby`
- [ ] `aria-level`
- [ ] `aria-live`
- [ ] `aria-modal`
- [ ] `aria-multiline`
- [ ] `aria-multiselectable`
- [ ] `aria-orientation`
- [ ] `aria-owns`
- [ ] `aria-placeholder`
- [ ] `aria-posinset`
- [ ] `aria-pressed`
- [ ] `aria-readonly`
- [ ] `aria-relevant`
- [ ] `aria-required`
- [ ] `aria-roledescription`
- [ ] `aria-rowcount`
- [ ] `aria-rowindex`
- [ ] `aria-rowspan`
- [ ] `aria-selected`
- [ ] `aria-setsize`
- [ ] `aria-sort`
- [ ] `aria-valuemax`
- [ ] `aria-valuemin`
- [ ] `aria-valuenow`
- [ ] `aria-valuetext`
- [ ] `autofocus`
- [x] `azimuth`
- [x] `baseFrequency`

> **2026-08-26 close:** `baseFrequency` applies only to `feTurbulence` and
> carries the complete SVG one-or-two-number grammar. One value supplies both
> axes; comma-wsp, leading plus, exponent, and the measured lone trailing comma
> are carried. Missing, malformed, unit-bearing, and overlong lists select the
> initial zero pair; either negative member makes the whole pair initial.
- [x] `bias`

> **2026-08-27 close:** convolution `bias` carries one signed SVG number with
> initial zero; missing, empty, malformed, unit-bearing, CSS-function, and
> CSS-wide text selects that initial. `divisor` carries the same one-number
> grammar. Missing, exactly empty, and explicit positive or negative zero use
> the kernel's ordered binary32 sum; a zero sum becomes one. A present nonempty
> malformed divisor uses one. Signed nonzero divisors remain active. The wider
> invalid-spelling matrix is measured, not all separately celled.
- [ ] `class`
- [x] `clipPathUnits`

> **2026-08-24 close:** the complete `userSpaceOnUse | objectBoundingBox`
> grammar is Chromium-baked, including the missing-value default, explicit
> user space, the exact object-box map, and invalid-value fallback. Percentages
> inside object-box content retain their viewport basis before that map;
> zero-area target boxes produce an empty clip.

- [ ] `crossorigin`
- [ ] `data-*`
- [ ] `decoding`
- [x] `diffuseConstant`
- [x] `divisor`
- [ ] `download`
- [ ] `dx`
- [ ] `dy`

> **2026-09-03 text split:** flat direct `<tspan>` dx/dy now carry complete
> unitless SVG-number lists inside the finite integral text domain. Members
> shift typographic characters without splitting shaping; a member assigned
> to the admitted combining scalar carries to the next character. The rows
> stay open for parent lists, wider value grammar, advanced text axes, and
> their filter/other applicability.
- [x] `edgeMode`

> **2026-08-27 close:** the complete case-sensitive `duplicate | wrap | none`
> grammar is Chromium-baked at actual input boundaries; missing and every
> invalid spelling select `duplicate`. The attribute's other listed
> applicability is blur, where current Chromium drops all spellings; one
> committed drop cell records that browser behavior.
- [x] `elevation`
- [x] `exponent`
- [ ] `fetchpriority`
- [x] `filterUnits`

> **2026-08-25 close:** the complete case-sensitive
> `userSpaceOnUse | objectBoundingBox` grammar is Chromium-baked. Missing and
> invalid values take `objectBoundingBox`; the explicit opposite changes the
> filter region against a discriminating blur.

- [ ] `fr`
- [ ] `fx`
- [ ] `fy`

> **2026-09-07 radial-circle split:** 127 Chromium-baked cells carry the
> signed number/percentage/`px` slice, independent template defaults, axis and
> diagonal bases, circle order, exterior focus, zero/equal/reversed radii,
> one-stop cone domains, spreads, transforms, and admitted paint clients.
> These three rows remain open: valid source-precision aliases and CSS
> comments are honored by Chromium but refused here, with no independent
> checklist row to carry that gap (gridaco/nothing#81/#89/#90). Wider units,
> computed functions, substitution, and CSS-wide context retain their own-row
> precedents; those do not excuse the precision/comment split. Twenty-seven
> exact-attribute refusal fixtures replace the former broad focal row.
> No CSS-property row changes. See the
> [radial-circle evidence](./svg-engine-of-record.md#radial-circle-split--2026-09-07).

- [x] `gradientTransform`
- [x] `gradientUnits`
- [ ] `href`
- [ ] `hreflang`
- [ ] `id`
- [ ] `in`
- [ ] `in2`
- [x] `intercept`
- [x] `k1`
- [x] `k2`
- [x] `k3`
- [x] `k4`

> **2026-08-25 close:** all four arithmetic coefficients carry the complete
> SVG number grammar and initial zero. Individual interaction, foreground,
> background, and constant terms are Chromium-baked; signs, decimals, and
> exponents are carried, and output channels clamp to the unit interval.

- [x] `kernelMatrix`
- [ ] `kernelUnitLength`

> **2026-08-27 close/split:** `kernelMatrix` carries the complete SVG
> number-list grammar and must contain exactly `order-x × order-y` values.
> Missing, malformed, non-finite, or wrong-count matrices produce the measured
> transparent result. Kernels at the measured native strategy boundaries—28,
> 29, 64, 65, and 256 coefficients—are exact; 257 coefficients produce the
> celled Chromium drop. Current Chromium also ignores every sampled valid and
> invalid spelling on diffuse lighting, with valid and invalid drop cells, and
> sampled specular controls reproduce that result. `kernelUnitLength` stays
> open until the specular primitive itself is admitted.
- [ ] `lang`
- [ ] `lengthAdjust`
- [x] `limitingConeAngle`
- [ ] `markerHeight`
- [ ] `markerUnits`
- [ ] `markerWidth`

> **2026-08-28 split:** the M1 marker viewport carries numeric and percentage
> width/height, `px`, missing/default, invalid, zero and negative behavior,
> direct-number normalization witnesses, and both case-sensitive
> `strokeWidth | userSpaceOnUse` unit branches. A whitespace-padded
> `userSpaceOnUse` is invalid in Chromium and selects the initial
> `strokeWidth`; that parser distinction is celled. CSS math, `var()`, wider
> units, CSS-wide values, resource-side cascade, and the M3 complete-grammar
> audit remain named work, so none of these rows closes.

- [x] `maskContentUnits`
- [x] `maskUnits`

> **2026-08-24 close:** both attributes carry their complete case-sensitive
> `userSpaceOnUse | objectBoundingBox` grammar, missing-value defaults, and
> invalid-value fallback. Committed Chromium evidence discriminates both
> coordinate systems for the source image and the hard mask region, including
> target fill-box mapping, stroke exclusion, viewport/`viewBox` percentages,
> and explicit spellings of every enum member.

- [ ] `media`
- [ ] `method`
- [x] `mode`

> **2026-08-26 close:** `mode` applies only to `feBlend` and carries the
> complete case-sensitive `normal | multiply | screen | overlay | darken |
> lighten | color-dodge | color-burn | hard-light | soft-light | difference |
> exclusion | hue | saturation | color | luminosity` grammar. Missing, empty,
> invalid, wrong-case, whitespace-padded, legacy camelCase, CSS-wide, and
> draft-only spellings select the initial `normal`; Chromium ignores the
> sampled `no-composite` spelling without changing a valid mode.
- [x] `numOctaves`

> **2026-08-26 close:** `numOctaves` applies only to `feTurbulence`. Missing or
> invalid integer text selects one, leading plus and surrounding SVG whitespace
> are carried, positive values cap at nine, zero reaches the selected formula,
> and a negative integer produces the measured transparent result.
- [x] `offset`

> **2026-08-30 close:** the shared attribute closes at both complete static
> grammars. On `<stop>`, a strict scalar `<number> | <percentage>` has initial
> zero, clamps to `[0, 1]`, then clamps to the preceding stop's used offset;
> equal values retain the hard transition. Source numbers use Blink's ordered
> binary32 evaluation before percentage normalization. On
> `<feFuncR>`/`G`/`B`/`A`, `<number>` has initial zero, retains Blink's measured
> lone-trailing-comma prefix, and affects only `type="gamma"`; percentages are
> invalid there. Missing, empty, malformed, unit-bearing, CSS-math, variable,
> CSS-wide, comment, and non-ASCII-whitespace spellings take the consumer's
> initial behavior. Four Chromium cells carry both grammars and their
> independent source-number witnesses. Transfer-function animation remains
> outside the static slice under the animation rows. The unrelated CSS motion
> `offset` property remains open.
- [ ] `onabort`
- [ ] `onafterprint`
- [ ] `onbeforeprint`
- [ ] `onbegin`
- [ ] `oncancel`
- [ ] `oncanplay`
- [ ] `oncanplaythrough`
- [ ] `onchange`
- [ ] `onclick`
- [ ] `onclose`
- [ ] `oncopy`
- [ ] `oncuechange`
- [ ] `oncut`
- [ ] `ondblclick`
- [ ] `ondrag`
- [ ] `ondragend`
- [ ] `ondragenter`
- [ ] `ondragexit`
- [ ] `ondragleave`
- [ ] `ondragover`
- [ ] `ondragstart`
- [ ] `ondrop`
- [ ] `ondurationchange`
- [ ] `onemptied`
- [ ] `onend`
- [ ] `onended`
- [ ] `onerror`
- [ ] `onfocus`
- [ ] `onhashchange`
- [ ] `oninput`
- [ ] `oninvalid`
- [ ] `onkeydown`
- [ ] `onkeypress`
- [ ] `onkeyup`
- [ ] `onload`
- [ ] `onloadeddata`
- [ ] `onloadedmetadata`
- [ ] `onloadstart`
- [ ] `onmessage`
- [ ] `onmousedown`
- [ ] `onmouseenter`
- [ ] `onmouseleave`
- [ ] `onmousemove`
- [ ] `onmouseout`
- [ ] `onmouseover`
- [ ] `onmouseup`
- [ ] `onoffline`
- [ ] `ononline`
- [ ] `onpagehide`
- [ ] `onpageshow`
- [ ] `onpaste`
- [ ] `onpause`
- [ ] `onplay`
- [ ] `onplaying`
- [ ] `onpopstate`
- [ ] `onprogress`
- [ ] `onratechange`
- [ ] `onrepeat`
- [ ] `onreset`
- [ ] `onresize`
- [ ] `onscroll`
- [ ] `onseeked`
- [ ] `onseeking`
- [ ] `onselect`
- [ ] `onshow`
- [ ] `onstalled`
- [ ] `onstorage`
- [ ] `onsubmit`
- [ ] `onsuspend`
- [ ] `ontimeupdate`
- [ ] `ontoggle`
- [ ] `onunload`
- [ ] `onvolumechange`
- [ ] `onwaiting`
- [ ] `onwheel`
- [ ] `operator`
- [x] `order`

> **2026-08-27 close:** convolution `order` carries one or two values; one
> supplies both axes, and Chromium truncates each finite value toward zero.
> Missing, empty, malformed, wrong-count, unit-bearing, CSS-function, and
> CSS-wide text selects the initial 3×3 order. A parsed non-positive member or
> an unconstructable finite area produces the measured transparent result. The
> wider invalid-spelling matrix is measured, not all separately celled.
- [ ] `orient`

> **2026-08-28 split:** static marker orientation carries explicit unitless,
> `deg`, `rad`, `grad`, and `turn` angles plus exact `auto` and
> `auto-start-reverse`. The two keywords are case- and surrounding-whitespace
> sensitive in Chromium while numeric angles accept SVG whitespace; invalid
> values select zero. CSS math, `var()`, CSS-wide/resource-cascade behavior,
> animation, and the complete M3 grammar audit keep the row open.

- [ ] `path`
- [x] `pathLength`
- [x] `patternContentUnits`
- [ ] `patternTransform`
- [x] `patternUnits`

> **2026-08-27 close/split:** the complete case-sensitive
> `userSpaceOnUse | objectBoundingBox` grammars, their different initials
> (`userSpaceOnUse` for content, `objectBoundingBox` for the tile), and invalid
> fallback are Chromium-baked, so `patternContentUnits` and `patternUnits`
> close. `patternTransform` stays open: translation, axis scale, reflection,
> and exact quarter turns are admitted through the transform presentation
> hint, but valid general rotations and shears cross the measured
> picture-shader precision boundary; one derived-template stylesheet
> `transform:none` provenance case also refuses by name. The shared CSS
> `transform` route remains separate and open: Chromium resolves an inline
> percentage translation on `<pattern>` against the root viewport, while the
> former tile-width basis changed 1,008 pixels at maximum delta 205. That
> computed percentage now refuses until its reference box is proved rather
> than invented (measured, not celled).

- [ ] `ping`
- [ ] `playbackorder`
- [x] `points`

> **2026-08-30 close:** the complete point-list grammar is Chromium-baked for
> both applicable elements. Empty and missing lists paint nothing; mixed
> comma/whitespace separators, sign-separated numbers, exponents, ordered
> source-number evaluation, and one trailing comma are carried. A final
> unmatched x coordinate, including one followed by a trailing comma, is
> dropped while all complete coordinate pairs remain. Every lexical or
> numeric parse failure instead clears the whole list; the committed matrix
> includes failures after complete pairs and after an unmatched x. Direct
> polygon/polyline geometry, one-point and two-point contours, marker
> topology, geometric clips, object-box bounds, and same-document use
> instances share the result. Nine new cells are exact through strict and
> best-effort admission with no declaration or tolerance.
- [x] `pointsAtX`
- [x] `pointsAtY`
- [x] `pointsAtZ`
- [x] `preserveAlpha`

> **2026-08-27 close:** the complete case-sensitive `false | true` grammar is
> Chromium-baked. Missing and invalid spellings select `false`; committed
> SourceAlpha and positive-bias pairs distinguish convolved alpha from
> preserved input alpha.
- [x] `preserveAspectRatio`
- [x] `primitiveUnits`

> **2026-08-25 close:** the complete case-sensitive
> `userSpaceOnUse | objectBoundingBox` grammar is Chromium-baked. Missing and
> invalid values take user space; the object-box branch scales each blur axis
> through the target fill-geometry box.

- [ ] `radius`
- [ ] `referrerpolicy`
- [ ] `refX`
- [ ] `refY`

> **2026-08-28 split:** numeric and percentage marker references are baked
> with and without `viewBox`, including negative values and direct-number
> normalization witnesses. Current Chromium drops the SVG 2
> `left | center | right` and `top | center | bottom` keyword sets to the
> initial zero; representative drop cells preserve that browser fact. Units,
> CSS-wide values, computed functions, resource-side cascade, and the full M3
> audit remain guarded, so both rows stay open.

- [ ] `rel`
- [ ] `requiredExtensions`
- [ ] `result`
- [ ] `role`
- [ ] `rotate`
- [x] `scale`
- [x] `seed`

> **2026-08-26 close:** displacement `scale` and turbulence `seed` each carry
> the complete signed SVG-number grammar with initial zero, including leading
> plus, exponent, and the measured lone trailing comma. Invalid, unit-bearing,
> percentage, CSS-function, and multi-member text selects the initial. Scale
> keeps its sign and fractions; the noise formula truncates fractional seed
> values toward zero as Chromium does.
- [ ] `side`
- [x] `slope`
- [ ] `spacing`
- [ ] `specularConstant`
- [ ] `specularExponent`
- [x] `spreadMethod`
- [ ] `startOffset`
- [ ] `stdDeviation`
- [x] `stitchTiles`

> **2026-08-26 close:** `stitchTiles` applies only to `feTurbulence` and carries
> the complete case-sensitive `stitch | noStitch` grammar. Missing, empty,
> invalid, wrong-case, whitespace-padded, and CSS-wide spellings select the
> initial `noStitch`; stitched fractional primitive regions are Chromium-baked.
- [ ] `style`
- [x] `surfaceScale`

> **2026-08-27 close/split:** the eight diffuse/light-only attributes tick at
> their complete signed SVG-number behavior. `surfaceScale` and
> `diffuseConstant` have initial one; an exactly empty attribute becomes zero,
> while whitespace-only or malformed text takes the initial. Surface height
> keeps its sign and a negative diffuse constant clamps to zero. Azimuth and
> elevation are signed and periodic. Spot targets default independently to
> zero. `limitingConeAngle` uses the measured 90-degree behavior when missing,
> zero, or outside ±90; a negative in-range angle equals its positive
> magnitude. Leading plus, exponent, trailing-comma prefix, finite extremes,
> underflow, and overflow fallback were measured across the family. The wider
> invalid-spelling matrix is measured, not all separately celled. Shared
> `x`/`y`/`z` remain open for their other element applicability, and
> `specularExponent` remains open for `feSpecularLighting` even though the spot
> light's initial one and inclusive 1–128 clamp are carried.
- [ ] `systemLanguage`
- [ ] `tabindex`
- [x] `tableValues`

> **2026-08-25 close:** the five function-parameter attributes close at their
> complete applicability to `<feFuncR>`/`G`/`B`/`A`. `amplitude` and
> `exponent` carry gamma's initial one; `offset` was left open here because it
> is a wider shared attribute, and later closes at its own cross-family row.
> `slope` carries linear's initial one, `intercept`
> its initial zero, and `tableValues` carries the complete SVG number-list
> grammar for table/discrete, including absent, empty, singleton, multiple,
> malformed, signed, exponent, separator, trailing-comma, and out-of-range
> cases. Blink's ordered source-number normalization, function arithmetic,
> clamping, and byte truncation are Chromium-gated. The wider shared `type`
> row remains open.
- [ ] `target`
- [x] `targetX`
- [x] `targetY`

> **2026-08-27 close:** both target coordinates carry the signed SVG-integer
> grammar. Missing values default independently to the floor of half their
> order axis. An authored lexical failure or integer-storage overflow selects
> zero; a valid negative or value outside its kernel axis produces the measured
> transparent result. Asymmetric x/y cells distinguish both coordinates.
- [ ] `textLength`
- [ ] `timelinebegin`
- [ ] `title`
- [ ] `type`
- [ ] `viewBox`
- [ ] `x1`
- [ ] `x2`
- [x] `xChannelSelector`
- [ ] `xlink:href`
- [ ] `xlink:title`
- [ ] `xml:space`
- [ ] `y1`
- [ ] `y2`
- [x] `yChannelSelector`

> **2026-08-30 split:** six exact Chromium cells carry the shared
> `x1`/`y1`/`x2`/`y2` subset on `<line>` and `<linearGradient>`: defaults and
> explicit zero, signed number syntax, axis percentages through `viewBox`,
> transforms and stroke geometry, same-document `<use>`, object-box and
> user-space gradient vectors, case-insensitive `px`, and independent template
> inheritance. Both actual admissions are pixel-identical to Chromium. The
> four rows remain open. Two valid long-decimal classes select Chromium's
> lower binary32 neighbour while the raw route selected the higher one, and
> CSS comments around valid numbers also need a tokenizer; neither gap has an
> independent checklist row. Case-insensitive `px` is admitted on gradients
> but remains a line-consumer refusal under the unit row; wider unit families,
> CSS math, custom properties, and CSS-wide values likewise retain their own
> rows and refuse by exact field. Finite percentage overflow, the unimplemented
> fixed used-value clamp, and a live user-space gradient on zero-area geometry
> are likewise registered before a frame can carry a wrong value. Two companion
> cells prove the zero-area unit split: object-box ramps are nothing before
> constant/degenerate classification, while exact user-space one-stop and
> linear/radial degenerate results resolve before the live-gradient boundary.
> At that split the corpus was 1,043 primitive cells plus 16 sampled frames;
> the named refusal register had 198 rows.

> **2026-08-26 close:** both displacement selectors carry the complete
> case-sensitive `R | G | B | A` grammar independently. Missing, empty,
> invalid, wrong-case, whitespace-padded, and CSS-wide spellings select the
> initial `A`; committed pairs prove that selection occurs on the
> non-premultiplied displacement image.
- [ ] `z`


### SMIL timing and animation attributes

- [ ] `accumulate`
- [ ] `additive`
- [ ] `attributeName`
- [ ] `begin`
- [ ] `by`
- [ ] `calcMode`
- [ ] `dur`
- [ ] `end`
- [ ] `fill`
- [ ] `from`
- [ ] `keyPoints`
- [ ] `keySplines`
- [ ] `keyTimes`
- [ ] `max`
- [ ] `min`
- [ ] `origin`
- [ ] `repeatCount`
- [ ] `repeatDur`
- [ ] `restart`
- [ ] `to`
- [ ] `values`
