# Can an outside author build the animation helper?

**M10D · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Brief](comparison-briefs.md#can-an-outside-author-build-the-same-tool)
· [Run the development harness](../../../sdk/python/harness/README.md)
· [Previous failure](completeness.md#where-the-author-gets-an-answer)

**Yes, when the author knows the target's clock.** A separate author
rebuilt the highlight and visibility helpers using the installed guide,
signatures and public calls. Both the resulting drawing and a later
edit matched the controls. A library receiving just a text or group
handle cannot establish whether its owner accepts animation before
adding a new child. Keep that narrower question for M11.

## Last train

The original sign fades in, highlights “train” and fades out. The
director interrupted the sign for four frames, then slowed only the
fade-in. [The consumer](../../../sdk/python/harness/last_train.py) uses
one visibility track on the parent, one opacity track on the text and
one fill track on a span. All three use the scene clock.

```python
from nothing import Scene
from last_train import highlight, visible_child

scene = Scene(480, 144, fps=24, background="#102038FF")
gate = visible_child(scene.group(), [(4, 12), (16, 28)], fps=24)
line = gate.text("Last", at=(32, 85), font="Avenir Next", size=52,
                 weight=700, fill="white")
line.opacity.linear([(4, 0), (20, 1), (26, 1), (30, 0)], fill="freeze")
word = highlight(line, " train", 8, 18, fps=24)
```

`last_train` is the outside library in the checkout. The first author
expected to select a substring and set child in/out points. Instead
they appended the literal separator with the word and used a group
hold. The first open-ended highlight failed because a hold needs two
keys. A key at zero plus the start key worked. An always-active word
needs only a static fill.

| Film frame | Original | Interrupted | Interrupted with slower fade |
| --- | --- | --- | --- |
| 11 | Gold | Gold | Gold at 43.75% |
| 12–15 | Gold | Hidden | Hidden |
| 16 | Gold | Gold | Gold at 75% |
| 18 | White | White | White at 87.5% |
| 20 | White | White | White at 100% |
| 28 | Hidden | Hidden | Hidden |

The [direct control](../../../sdk/python/harness/test_composition.py)
uses `during` for the first cut and one parent hold for the two
openings. Both use `cue`. The retained case matched the independent
author's three drawings byte for byte. [Strict picture checks](../../../sdk/python/harness/pictures.py)
compared them against a separate calculation of color and opacity,
with no grouping or interpolation in the reference. All 108 comparisons
passed on Apple M4 Pro Metal, including the backward and repeated seeks.

Moving the end of the fade from 8 to 20 required rebuilding the track.
`set_key` changes a value at an existing address. The author also
tried an overlapping fade from 4 to 20 that releases to the original.
All 31 pictures matched the rebuild. It left two tracks to maintain.
Rebuild from source for this revision. Keep the overlap for cases
where retaining the exact live label matters.

## What survives a refusal

The first attempt appended an idle span or empty group, then tried
its hold. A missing rate failed after either insertion. A bad active
color failed after the idle word was already present. All three old
snapshots survived. **All three live drafts changed.** Retrying with
the right color produced the word twice.

| What the caller has | What worked | What it cannot establish |
| --- | --- | --- |
| A scene the author created | Retain its fps, check all interval edges and call `paint.solid` on both colors before appending. | A supplied rate cannot prove that a borrowed handle belongs to that scene. |
| A complete scene with a known child | [`controls(scene.freeze()).fps`](../../../sdk/python/README.md#discover-a-drawings-controls-experimental) returns the rate or `None`. Refuse timed work before insertion. | An unfinished inline sequence or an action awaiting a play can block the freeze. |
| Only a text or group handle | The installed [recipes](../../../sdk/python/src/nothing/recipes.py) check the actual target. An outside wrapper can confine edits to handles it created. | A timed scene supplied alongside an unrelated untimed handle still left partial content on both targets. A wrapper rejecting strangers also excludes valid borrowed handles. |
| A whole retake | Build a fresh candidate from retained source. Accept only a successful freeze. | A frozen drawing cannot restore live handles. A successful group addition remains if a later, independent word call fails. |

With the correct owner, the author's checks preserved both the live
draft and the saved bytes. Correcting the color on the same line
matched one clean addition. On the untimed draft, the same handles
accepted static artwork. Animation required a timed rebuild. A
separate trial rehearsing additions on a throwaway scene matched all
128 same-owner cases, including 94 clean refusals. A rehearsal cannot
detect a mismatched owner either.

The maintained comparison also reserves room for the last picture.
A raw key accepts frame `2**32 - 1`. A recipe that needs an unsigned
32-bit frame count must reject it. The first outside version accepted
that address and required fps even for static text. The retained case
corrects both differences and tests open ends.

We reran the 128 cases against the retained consumer and varied
the active and idle colors over 3,025 combinations of color, clock,
interval and text state. With two bad colors, checking idle first
could raise a type error while the installed recipe reported the
invalid active value. Checking interval, active, idle and then clock
matched the exception class and output on the full sweep, with
144 accepted combinations and 2,881 clean refusals. Diagnostics
can differ. The [regression](../../../sdk/python/harness/test_composition.py)
keeps a small failing pair and a successful retry.

The 20 portable consumer cases and 246 package tests passed on
CPython 3.11–3.15. The wheel and source archive rebuilt byte for byte
against the private dev20 kit. No copies of the harness shipped.

## Six decisions

| Question | Disposition |
| --- | --- |
| Without it | A span hold and one parent hold reproduce both revisions. A preflight or a fresh candidate is necessary to protect a live draft. |
| Ship it | Keep the current helpers experimental. The second interval alone provides no reason for a new public scheduler or visibility API. |
| Owner | Python owns the schedule and retry policy. The SDK knows the target's timing capability. The renderer establishes the picture. |
| Name | The author searched for highlighting and visibility. Describe `cue` as appending a literal span, `during` as creating a group. Neither selects existing copy or retimes the child. |
| Use | Let the author retain the child and edit the span after freezing. Check that each failed addition leaves the next valid edit equivalent to starting clean. |
| Neighbours | [Timing and exposure](../../../sdk/python/harness/test_composition.py) both derived the same openings. Timing rejected an early deadline. Clipping a sheet preserved the remaining hold. Neither checks a target or rolls back writes. Keep these value tools separate. |

**M11 question.** Is a read-only answer about timing on the actual
target sufficient for a second independent helper that must work on
borrowed handles? Try a valid unfinished draft and a mismatched owner.
A co-operating author can already supply a clock or rebuild. Defer
general draft inspection, transactions and a second set of validators.

## Repeat the handoff

Give a fresh author the installed wheel and only the first brief. Ask
for predictions before inspection. Record the first refusal and keep
the first script unchanged. Supply the interruption and validation
cases only after the first result. Use a different revision for an
author who knows this one.

1. At 24 fps show “Last train” on [4,28). Highlight the second word
   on [8,18). Fade from 0 to 1 over frames 4–8 and back over 26–30.
   Use documented calls without delegating to the recipes under test.
2. Hide [12,16). Move full opacity to 20. Keep the other keys fixed.
   Predict the first resumed frame and the word change.
3. Attempt the same additions on an untimed scene. Try a late invalid
   color on a timed line. Compare the live draft, the earlier snapshot
   and a corrected retry with a clean build. Try an unrelated clock.

The original author was a coding agent on this Mac. The installed
wheel contained no harness. The repeatable checks preserve behavior.
The [independent artist session](artist-handoff.md#artist-session)
remains open.
