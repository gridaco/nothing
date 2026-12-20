# How domain APIs build on smaller operations

This survey asks what a higher-level operation takes from its caller,
what the caller gets back, and what can be replaced. Links point to
upstream API manuals and worked examples, reviewed 15 December 2026.

## Who owns the drawing?

**[Jetpack Compose layers](https://developer.android.com/develop/ui/compose/layering).**
Runtime supports composition and state. UI supplies layout and drawing.
Foundation provides reusable building blocks such as rows and columns.
Material supplies a particular design system. Each layer consumes public
operations below it.

```text
Runtime → UI → Foundation → Material
                         ↘ custom design system
```

The documented button example replaces the Material surface with a row
and a gradient. It can still use Material typography. Rebuilding one
component leaves the rest of the design system available.

**[Seaborn plotting functions](https://seaborn.pydata.org/tutorial/function_overview.html).**
An axes-level function accepts a Matplotlib `Axes` through `ax=`, adds
artists and returns the axes. Without an explicit target it can consult
the current axes. A figure-level function such as `relplot` manages the
figure through a `FacetGrid`. It can arrange subsets into panels and
coordinate the legend. Choosing the latter also gives the library control
of layout. The two calling conventions solve different ownership problems
within one subject.

## What does the library return?

| Mechanism | Input and output | Consequence |
| --- | --- | --- |
| [D3 linear scale](https://d3js.org/d3-scale/linear) | A domain and range configure a callable mapping. Numeric ranges also support inversion. | The mapping is useful without a chart. Outside-domain values extrapolate by default. Clamping is a separate choice. |
| [Observable Plot marks](https://observablehq.github.io/plot/features/marks) | Mark constructors describe visual elements. One plot can combine an area, a line and a rule at zero. | A reader can remove the area or change the baseline without replacing a chart type. |
| [Remotion captions](https://www.remotion.dev/docs/captions/create-tiktok-style-captions) | Timed text becomes pages containing start times, durations and tokens. | Segmentation can be inspected separately from typography. In the worked example a 1,200 ms grouping threshold yields a 1,220 ms first page. A word boundary affects the break. |
| [Remotion TransitionSeries](https://www.remotion.dev/docs/transitions/transitionseries) | A sequence of scenes can contain transitions with timing and presentation, or overlays at cuts. | An overlap reduces running time. An overlay leaves the timing intact. Two 60-frame scenes overlapping for 10 frames occupy 110 frames. With an overlay alone they occupy 120. |

## What needs information outside a single object?

**[OpenTimelineIO time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html).**
A clip's media reference supplies an available range when known.
`source_range` expresses the intended trim in clip time.
`trimmed_range()` uses that choice or falls back to the available media.
`range_in_parent()` locates the use in its parent. Adjacent clips in a
track meet at an exclusive end. A transition can extend the media needed
for `visible_range()`. Duration, source availability and parent placement
therefore answer different editorial questions.

**[OpenUSD UsdSkel](https://openusd.org/dev/api/usd_skel_page_front.html).**
The interchange schemas carry skeletons, animations and bindings.
[UsdSkelCache](https://openusd.org/dev/api/class_usd_skel_cache.html)
separates a direct skeleton query from finding how geometry is bound.
`GetSkelQuery` can start with a known skeleton. Discovering a skinning
query for a prim requires populating the cache from its skeleton root
with a traversal predicate that visits the prim. That traversal resolves
inherited bindings. A query over resolved scene relationships needs
more context than reading the local attributes.

## What does a maturity label promise?

The [tidyverse lifecycle](https://lifecycle.r-lib.org/articles/stages.html)
assigns stages to individual functions. An experimental function permits
breaking changes. Stable functions carry compatibility expectations.
A superseded function has a preferred successor and still receives
critical fixes. Deprecation signals intended removal, with guidance for
callers. A recommendation to use a better operation and a deadline for
migration are independent decisions.

## How does a vocabulary stay useful as it grows?

The [Via ledger](https://github.com/softmarshmallow/via/tree/main/docs/ledger)
classifies a practitioner term twice. Its
[archetype](https://github.com/softmarshmallow/via/blob/main/docs/ledger/archetypes.md)
describes the operation. An owner indicates who might provide it.
A separate evidence field identifies what has actually been demonstrated.
The [checker](https://github.com/softmarshmallow/via/blob/main/tools/ledger_check.py)
checks names, categories, evidence pointers and counts.

The [review report](https://github.com/softmarshmallow/via/blob/main/docs/reports/revisit.md)
describes a different check. A reader classified a sample without seeing
the original assignments. Reviewers also examined what each positive claim
could establish. A valid path could still point to an example that did
less than the row claimed.
