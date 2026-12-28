# Deliver a replacement shot

**M7C · Stellar Parallax r3 · Internal trial · 17 December 2026 · `0.9.9.dev17`**
· [Installed example](../../../sdk/python/README.md#replace-a-shot-and-deliver-the-film-experimental)
· [First edit](stellar-parallax.md) · [Extended edit](project-time.md)
· [Next decision](milestones.md#next-decisions)

A meteor crosses the view through the train window. Cut away to the
passenger trying to cover Vega with a thumb. When we return, another
meteor is already moving. Keep the lettering, subtitles, train sound
and the quiet last shot.

The artist delivered a silent 20-second movie at 24 fps. One version
lasted only ten seconds. Both played the first shot. The second use
decided whether the take was long enough.

## Keep both trims

Here `film` is the [4,080-frame edit](project-time.md#the-telescope-edit).
The author supplies the shared drawings, brush tips, train recording and
license in `assets`. The movie came from a separate render of the window
with an animated aurora and two meteor passes. The edit accepts the
encoded movie without access to the producer.

```python
from nothing.delivery import deliver, inspect

revision = film.replace_source("this-window.nothing", "takes/meteor.mp4")
last = revision.excerpt(start=revision.duration - 720, duration=720)
art = {path: page for path, page in drawings.items() if path != "this-window.nothing"}
files = revision.files(drawings=art, timelines={"last-30": last})
receipt = deliver("review", files, assets={**assets, "takes/meteor.mp4": movie},
                  also=("thumbnail.nothing",))

first, again = inspect("review").uses("takes/meteor.mp4")
assert again.source_time(3816).frame(fps=24) == 408
```

| View | Full film | Last 30 seconds | Movie frames |
| --- | --- | --- | --- |
| Window | [3408, 3648) | [48, 288) | [0, 240) |
| Across the lake | [3648, 3816) | [288, 456) | Separate artwork |
| Return | [3816, 3888) | [456, 528) | [408, 480) |

The [timeline](../../../sdk/python/src/nothing/timeline.py) makes a new edit
and rechecks track admission. It matches exact paths on its own rows.
Earlier excerpts stay independent. Rebuilding the excerpt keeps both
references aligned. Each index changed on just two lines. Of 57 files,
54 were unchanged, two indexes changed and one drawing gave way to a movie.

Nothing previously checked a direct movie's duration without advancing to
the placement in-point. A late cut could pass preflight and ask for a
frame beyond the end. [Media preflight](../../engine/src/media/assets.rs)
now checks the same start as playback. The regression uses seven frames
of animated WebP. A second two-frame window at five passes. At six it
fails. The ten-second film take now fails with
`requested [408,480), available [0,240)`.

## Move the whole project

The previous script copied its artwork directory and a known sound.
That worked until a recipient needed to establish which files a reader
actually saw. Counting the 21 definitions in the main edit misses the
nested paintings and brushes. A recursive folder copy could carry
other work and still omit a file reached outside the folder.

[Delivery](../../../sdk/python/src/nothing/delivery.py) writes an explicit
file table to a fresh staging folder. Each supplied index opens on
its own, plus any named standalone drawings. The [CLI](../../cli/README.md)
option `inspect --check-inputs` runs CPU preflight and reports paths
from [the existing loader observations](../../engine/src/project_watch.rs)
beside the occurrence tree. Plain inspection keeps its existing output.
The SDK refuses undeclared observed inputs and missing families before
renaming the folder. No Python XML parser or second timeline reader is
needed.

| Reader entry | Original | With movie |
| --- | ---: | ---: |
| Film | 54 | 50 |
| Last 30 seconds | 30 | 26 |
| Cover | 21 | 21 |
| Distinct inputs across all three | 56 | 52 |
| Explicit files delivered | 57 | 57 |

The license travels in both deliveries. Four paintings used to make
the movie also travel with the revised cut so the artist can return to
them. Nothing no longer opens them through the movie. The producer owns the
source files behind an encoded take.

The sky producer used the same operations in reverse. Open the window
as a standalone drawing. Collect just its 11 inputs from a trusted
folder. Preserve the old sky under another name, then layer the aurora
over it in a new drawing. The resulting 13 inputs, including the index,
matched every file Nothing read from the original producer's broader copy.

```python
root = original.resolve()
window = inspect(root / "this-window.nothing")
assets = {p.relative_to(root).as_posix(): p for p in window.inputs}
assets["art/deep-blue.nothing"] = assets.pop("art/late-blue.nothing")
files = take.files(drawings={"art/late-blue.nothing": evening()})
deliver("board", files, assets=assets)
```

After moving the project call `receipt.verify(moved)`. This compares
SHA-256 for each supplied file, then rechecks dependencies and font
availability. A child index can use `../` within the delivery. Uses
are keyed by the opened edit's definition IDs, so the excerpt calls
`uses("../takes/meteor.mp4")`. The API includes disabled occurrences
and uses Nothing's clipped in-points for nested cuts. It cannot tell whether
a foreground painting hides a particular pixel.

The [reader tests](../../../sdk/python/parity/test_delivery.py) exercise
nested trims, a disabled overlay, a missing font, a bad alternate edit,
an unreadable cover, a reachable outside file and an alias through a
staging folder name. The [author tests](../../../sdk/python/tests/test_delivery.py)
also cover path collisions, failure cleanup and preserving the old edit.

## Who chooses a take

The rehearsal reopened the original after a missing `art/brushes/wash.png`,
a missing `sound/train.opus` and the short movie each failed in a fresh
folder. A complete candidate moved to a path with spaces and a number
sign. Replacing its movie bytes afterward failed receipt verification.

A private single-editor script compared both request number and edit
bytes before accepting a result. It refused an older request against
the same edit, then a current request after slipping the return from 408
to 407. This simulates completion order. The separate [operator trial](../../../sdk/python/experiments/replacement/README.md)
runs real workers. A checksum establishes bytes, while the host owns
freshness and approval. Concurrent writers and crash recovery remain open.

## Six decisions

| Question | Decision |
| --- | --- |
| Ship | Keep the three operations experimental in the private wheel. A second production and an independent recipient still matter. |
| Owner | The timeline revises placements. A library stages files. Nothing resolves, checks and renders. The producer vouches for its material. The host chooses a candidate. |
| Names | `replace_source` acts on every direct use. `inspect` reads one entry. `deliver` writes a fresh folder and returns a receipt. Keep them off the four core imports. |
| Ergonomics | One file table from `Timeline.files()`, a mapping of extra destinations to local files and explicit standalone entry points. Check an exact source clock with the same `source_time` used in authoring. |
| Without it | Rebuilding rows by hand risks losing a marker or the late in-point. Copying a directory and checking the main index misses alternate entry points. Keep simple byte export available. |
| Neighboring tools | Reuse the watcher and inspection projection. Keep the existing editor for changes to received files. No new format, persistent project manifest, acceptance service or renderer is needed. |

## Evidence and limits

- The new writer reproduced all 57 files of the previous extended edit.
  Both revisions agreed on 4,080 film states and 720 excerpt states
  after accounting for the two replacements. The 36 film and 11 excerpt
  marker occurrences matched. Sixty strict frame requests included both
  sides of the cuts, repeated seeks and the return before the first shot.
  The sampled excerpt matched its parent. Only the intended samples changed.
- Nothing exported the revised final 720 frames at 1920 × 1080, 24 fps with
  no diagnostics. FFmpeg decoded identical signed 16-bit train audio from
  the old and new endings. The complete film was checked and sampled.
  The export comparison covers the ending.
- On Apple silicon, the private wheel passed 394 checks per
  CPython 3.11–3.15, including 235 producer, 64 parity and 41 native film
  tests. Six additional editor checks passed per version and five operator
  checks on 3.13. The guide ran 35 programs. Pyright checked the package,
  guide and author. The format and editor suites passed 77 and 132 tests.
  A rebuild from the source archive reproduced the wheel. Six editor
  tests passed at each step of dev16 → dev17 → dev16 on 3.13.
- Installing offline from the extracted kit in a new 3.13 environment
  reproduced both 57-file projects and the separate sky project byte
  for byte. The inspection and failure rehearsals passed there too.
- Use trusted projects with a single writer. The native loader reads paths
  before the SDK checks membership. The receipt covers supplied files and
  observed dependencies. Unrelated extra files, installed font identity,
  opaque producer internals and GPU rendering need separate review.
  The relocation stayed on one machine. Artist acceptance is open.
