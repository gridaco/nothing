# libnothing compatibility decision

**M4B · 16 December 2026 · Private build `0.9.9.dev1`**

**Superseded for new callers · 18 December 2026.** [First SDK introduction](../../../sdk/README.md)
replaces the two checkout packages. From dev22 the sole Python import root
is `nothing`, with native project editing under `nothing.editor`. JavaScript
uses `libnothing` and `libnothing/runtime`. There are no old import aliases.
The historical comparisons below apply to the named wheels. Replaying
[private dev21](api-review.md#comparison-and-rollback) requires the saved
wheel, its callers and the [historical version base](../../RELEASING.md#libnothing-and-the-runtime-version).
For the current packages, follow the [native runtime setup](../../../sdk/README.md#locate-the-native-runtime).

The [M8 review](artist-handoff.md#what-the-build-proved) records the
dev20 artifacts, same-version upgrade hazard, rollback and native
checks. The [artist session](artist-handoff.md#artist-session) is optional.
The [M10F dev21 trial](authoring-playback.md#fix-the-answer-at-the-point-of-use)
corrects duration guidance and raises `TypeError` for unsupported key
containers. A short list or tuple still raises `ValueError`. Accepted
inputs and saved bytes are unchanged. Keep the M8 control on dev20.

The scope below records M4B. The later [M7A and M7B trial](project-time.md)
adds experimental project authoring in `nothing.timeline` and retains
the separate editor import. [M7C](delivery.md) adds `nothing.delivery`
in dev17. Its optional inspection and handoff calls require Nothing with
`inspect --check-inputs`. In-memory timeline authoring remains independent.
[M7D](coordinated-motion.md) trials a pure `nothing.recipes.vertex_progress`
calculation in dev18 with ordinary tracks. [M7E](pip.md) uses the same
wheel for a second production and an independent retail revision.
[M5J](film-toolkit.md) compares the film tools on that same build.
Its local recipe decisions leave the distribution and public support
scope unchanged.

The [dev19 inspection trial](inspection.md) reads one drawing's controls
using the standard library. Entry-bound measurement requires a matching
Nothing CLI with `measure-text --entry`. The earlier CLI still measured the
isolated line identically and rejected the new option. The SDK propagates
that refusal. Retrying without the entry could silently change the face.
Neither trial changes NCF or the public support decision.

**Use the Nothing release number for the SDK.** NCF owns the file format.
Nothing follows its major and minor numbers and can issue a patch while the
format stays unchanged. Python users can therefore identify the matching
native release from the package version. A later product rename can
retain that sequence.

The latest native release observed was 0.9.8. This development build targets
the next patch. It reserves no public version. A future public build must
match the actual reviewed tag, including its prerelease phase. See the
[release mapping and local checks](../../RELEASING.md#libnothing-and-the-runtime-version).
The [original PyPI package](https://pypi.org/project/libnothing/0.0.1a1/)
and [first internal trial](alpha.md) keep their existing identifiers.

## What an author can depend on

| Surface | Decision for the next release |
| --- | --- |
| `nothing.Scene` and `Drawing` | Keep documented shape, group, text and track operations. A frozen revision keeps its NCF bytes after later edits. Internal handle classes stay private. |
| `nothing.Source` | Keep exact local times, half-open duration, prevalidated ordered batches and repeated calls. Producers own replay, caching and outside tools. |
| `nothing.render` | Keep explicit native rendering of a frozen drawing with ordered PNG results. A separate compatible CLI owns evaluation. |
| `python -m nothing` | Keep a runnable, editable example through the installed package. Wording and film content can change. |
| Earlier editor import | Preserve the existing editor and pending-edit validation. The [same implementation](../../../sdk/python/src/nothing/editor.py) ships in the wheel. |
| `nothing.recipes` | Keep `during`, `Word`, `pages` and `cue` opt-in and experimental. Pin the exact build when relying on them. |

For a Nothing patch, run existing scripts and the editor round trip unchanged.
Review incompatible changes to documented core behavior separately with
migration examples. Recipe changes need a ledger entry and an equivalent
direct example. This build adds no top-level name, native runtime, timeline
builder or file convention. The [private reader](runtime.md) stays outside
the distribution.

## Upgrade and rollback

Use the [installation and edit example](../../../sdk/python/README.md).
The combined wheel requires **Python 3.11+**. Use one environment for the
wheel and a separate one for the checkout-only editor. Installing
both gives two distributions ownership of the same editor module.

Python 3.9 and 3.10 have reached [upstream end of life](https://devguide.python.org/versions/).
A scratch 3.9 port passed the Python checks. It required alternate typing,
dataclass construction and test utilities. Keep the current implementation
and test the actual migration instead of maintaining that port. On these
older interpreters, pin `libnothing==0.0.1a1` for editor work. Create a
newer environment to use `nothing`.

On a supported interpreter, install the new wheel into a clean environment
or upgrade the earlier `libnothing` install. Existing editor scripts keep
their import. To roll back, reinstall the previous wheel. Returning to
`0.0.1a1` removes the `nothing` import. Keep the Python scripts and generated
files. The older editor reopened a drawing made by the new package.

## Why the recipes stay experimental

**One sign, two openings.** Show OPEN on frames 6–21 and 38–57. A child
already has a fade. Change its opacity at frame 12 from 1 to 0.5.

```python
gate = scene.group(opacity=0)
gate.opacity.hold([(6, 1), (22, 0), (38, 1), (58, 0)], fill="freeze")
sign = gate.group(opacity=0)
fade = sign.opacity.linear([(0, 0), (12, 1), (44, 1), (56, 0)], fill="freeze")
fade.set_key(frame=12, value=0.5)
```

Two `during` groups required two children and two fade edits. Changing
only the first left frames 38–43 stale. A single outer `during` and a
nested hold for the gap kept one child at the cost of one extra group.
The direct hold above kept a single editable fade. The complete versions
matched frame by frame across 59 strict renders each, before and after
the revision. Keep `during` for a single interval.

**“Wait. Wait.” / “Wait. My keys!”** An additional “Wait.” on the first
page moved the second page's first word from index 2 to 3. Its ID stayed
`pivot`. Turning three frames before the word moved the cut from 21 to
27. The active interval changed from [24, 33) to [30, 41). Both page
turns and both highlight boundaries passed native rendering.

Plain slicing by ID and `pages` gave identical NCF. Using `cue` or two
fill keys also gave identical NCF. Searching by copy or keeping index 2
selected the wrong occurrence. Only `pages` caught duplicate IDs and
overlaps in this comparison. The producer supplied those IDs. Try a real
revised transcript with multiple page breaks before promoting the helper.
The two briefs used invented data and a coding agent. The artist handoff
remains open. `during` and `cue` also use internal validators to avoid
partial edits. Review that dependency before claiming that a third-party
library can offer the same guarantee.

## Verification

Built at `2026-12-15T16:05:09Z` on Apple silicon with
uv 0.9.26 from a private working tree with uncommitted changes. Native
checks used an editor-enabled release build of Nothing with Arial.
The Nothing tag is a numbering reference.

| Python on this Mac | Observations outside the checkout |
| --- | --- |
| 3.9.6, 3.10.19 | With all three versions available offline, pip kept `0.0.1a1`. Direct installation of the development build failed before replacement. The six editor tests and a saved edit still passed. |
| 3.11.14, 3.12.12, 3.13.11, 3.14.2, 3.15.2 | Each passed 32 unit, three installed-package, two example and four native tests. Upgrade from both prior versions, rollback to the old editor, removal and clean reinstall passed. The six original editor tests passed at each installed step. |

The isolated import check ran with the editor blocked and PATH empty.
The guide's native edit changed only the first shot's background. All
eight installed Python files match M4A byte for byte. Twine 7.0.0 strict
checks passed. A separate build from the source archive reproduced the
wheel. The version checker refused a stale base, a final tag for this
private build, an extra wheel and a modified editor module.

| Archive | SHA-256 |
| --- | --- |
| `libnothing-0.9.9.dev1-py3-none-any.whl` | `d972856f18e33ee94fde4fe590492548514f96c52b94ae3ed23be2800080e1fa` |
| `libnothing-0.9.9.dev1.tar.gz` | `9ffd3ec4c872aa59887121818206390211cfae8588545fc9c88ac758b0af67b2` |

**Keep the build private.** Hosted CI, other platforms, trusted publisher
settings and registry verification remain untested. The publishing work in
[issue 199](https://github.com/gridaco/nothing/issues/199) remains open.
