# Two birds and one retimed slide

**17 December 2026 · Private TypeScript spike against libnothing 0.9.9.dev19**
· [Paired scripts](paired-authoring.md) · [Acceptance cases](behavioral-parity.md)
· [Builder alternatives](authoring-core.md)

**Follow-up.** [Station and Lucky Cats](paired-films.md) exercised
retained tracks, known shots and composition ownership. The
[18-case review](authoring-review.md) includes the later B6 render.
The results below describe the earlier bird and slide build.

**Two independent writers handled these revisions.** Keep the
language-native builder as the baseline. The first real failures came
from JavaScript option handling, before a shared Rust implementation
would have received a complete edit. This exercise does not settle the
cost of maintaining either architecture across a full profile.

A standalone TypeScript script inspected the received bird, placed it
twice and kept a handle to the right copy. A second script directed a
slide through two plays. Both used the calls in the [bird](paired-authoring.md#let-the-second-bird-answer)
and [marker](paired-authoring.md#fit-the-second-play-exactly) briefs.
No Python process, editor or renderer was needed to author either in JS.
A separate Python consumer produced its own files using the installed
wheel. N4 received both sets.

## What matched

Nine pairs matched in editable structure. Eight matched byte for byte.
The ninth used `0.0` and `1.0` in Python and `0` and `1` in JS for
the blink values. We compared the values as exact numbers while keeping
every time token, link, play, child order and explicit zero. Two cases
deliberately authored links the receiver should refuse at 24 fps.

| Case | Observation |
| --- | --- |
| Two bare birds, delayed take, blink and restored take | Both scripts kept two links to [one source](../../../ncf/docs/media/bird-pair/bird-hop.nothing). The right bird peaked at 14 and 34 and closed its eye at 8. Only its eye region at frames 1–11 changed with the blink. The left stayed identical. Clearing both assignments restored each writer's original bytes. |
| Unknown `wink` and mixed units | The reader rejected the typo on a raw link. Removing that spelling preserved the delay. With a fixed parent at 24 fps, 20f followed by 1/2s passed for a 48 fps child, coincided at 40 and reversed at 24. Both invalid orders failed. |
| First slide and repaired slide | The second play exactly filled a 16-frame budget. An attempted change to 2× with the old fades preserved the old start and schedule. A single corrected edit on that handle kept the first play, explicit repeat of one and zero-frame exit fade. |
| Precision drawing | At 30000/1001 fps, frame 1 and 1001/30000 s collided. A key 10⁻³⁰ s later remained distinct in each document. Both passed native checking. |

**The exact boundary mattered.** The [earlier floating-point calculation](shared-sdk.md#what-parity-can-guarantee)
refused a valid edit. With integer ratios in TypeScript and fractions
in Python, both writers and the native checker accepted the exact fit
and a fade 10⁻³⁰ s shorter. All three refused a fade 10⁻³⁰ s longer.
The native negative cases bypassed the writers so local rejection
could not mask a permissive reader.

The marker center was 14 at frame 20 when the second pass began with
the first pass's envelope still running. After retiming it was 22.5 at
27 and 10 at 30. Freezing the play preserved the [track's own release](../../../ncf/spec/performances.md#local-time).
We checked static dots at the expected positions independently of both
writers and compared decoded RGBA across writers.

## What failed first

| Ordinary JS call | Initial result | Correction |
| --- | --- | --- |
| `again.retime({ fadeOut: undefined })` | A spread replaced the previous fade with an absent field. The same fault could reset rate and repeat. | Refuse explicit `undefined` before committing a change. Omitting a field preserves it. Explicit zero stays writable. |
| `page.sequence(art, { start: 0, duration: 48, sourceStart: seconds(1) })` | An unsupported option silently produced a zero in-point. | Refuse the unsupported option before inserting the placement. This spike handles only a zero in-point. |

Both cases already failed the strict TypeScript literal checks. Plain
JS exposed the missing runtime checks. The consumer suite reproduced
both failures, then passed all nine tests after the fixes. Include
untyped calls and previously populated drafts in any future comparison.

## Coverage and limits

| [Case set](behavioral-parity.md) | Standing after the spike |
| --- | --- |
| B1–B3 | Exercised in both languages, including parent discovery, duplicate-key refusal before and after a valid edit, restoration and repeated seeks. |
| B4–B5 | Raw links exercised in both. The [known shot](../../../sdk/python/tests/test_performance.py) and matching-rate composition path ran only in Python. |
| B6 | JS checked a delay and weight sharing a name in the saved assignments. The [subsequent paired render](authoring-review.md#one-name-two-controls) exercised zero and release on a keyed source. |
| T1–T3 | Exercised in both languages with independent acceptance, refusal, recovery and picture checks. |
| V1–V5 | Exercised precision, conversion failures, omission, caller mutation, cross-scene ownership and incomplete-action recovery. Individual key replacement and composition file maps remain Python-only in this study. |
| S1–S3 and C1 | Outside this first run. See [the second run](paired-films.md). |

**Reproduction record.** The private kit contains both source consumers,
the pinned JS build, the Python wheel, the original bird and independent
structure and native checks. A clean unpacked build reproduced the tested
drawing bytes. Node 24.14.0, TypeScript 7.0.2, saxes 6.0.0, Python 3.13
and Pillow 13.0.0 were used. The debug N4 CLI ran on Apple M4 Pro with
Metal. Per writer, nine valid and five intentionally invalid inputs
received the expected native check result. **331 strict frame requests**
covered 165 per writer plus one static reference strip. Repeated visits
matched. This evidence is local to those builds and the two briefs.

A browser build, general JS SDK, cross-language release gate, shared
Rust builder and the [M8 artist handoff](milestones.md#next-decisions)
remain separate decisions.
