# What happens when I run my program twice?

**Stage 3 · Sketches, review and revision** · [Design doctrine](../design.md) · [Study plan](../study.md) · [Jobs r1](../jobs.md)

Start with the [cover comparison](#one-cover-five-ways) below. Then read
the [independent review and two revealed jobs](review.md) before the
[five second attempts](revisions.md). No programming model has been chosen.

In each column of this study the package is called `libnothing`, imported
as `nothing`. The five sketches offer incompatible answers to the same
questions. Try one job across the row before reading a whole candidate.
All Python here is illustrative. A proposed facility can require significant
new work even where the consumer's task is simple.

| First draft | A second run | Where to look for the cost |
| --- | --- | --- |
| [Values](values.md) | Returns a second answer. The first can still be inspected. | Rebuilding parents and carrying source details through a change |
| [Objects](objects.md) | Mutates the same objects if reused. A new construction starts a new graph. | Object lifetime, callback dependencies and the meaning of export |
| [Performance](performance.md) | Records a second take. Either take can play without the story running again. | Upfront work and changes the performance never visited |
| [Session](session.md) | Acts on the running document, possibly including unsaved changes. | Host availability, remote reads, rollback and stale state |
| [Requests](requests.md) | Answers another request. A host can reuse an accepted result if its inputs still match. | Work left to the producer and to the host that accepts results |

## One cover, five ways

A creative coder needs the cover at frame 36 of a two-second wave.
The editor asks for it before anyone presses play. The first dot should
be at y = 60. Here is the consumer's call in each draft, with the setup
in the linked examples. Treat each line independently.

```python
cover = n.image(wave(Fraction(36, 24)))           # Values
s.at(36).png("cover.png")                        # Objects
loop[36].png("cover.png")                        # Performance
show(36)                                        # Session
cover = n.ask(wave, times=[Fraction(36, 24)])    # Requests
```

The calls are all short. To predict the cost, ask **what had to happen
before that line** and **what happens when the author changes the formula**.

| Approach | Before the call | At the next revision |
| --- | --- | --- |
| Values | Define a function that returns a page | Compute a new page. Both versions can coexist. |
| Objects | Create 16 dots and bind a function to each center | Rebind or rebuild. A retained sample and a live field answer different questions. |
| Performance | The first attempt records 48 frames, including 47 the cover never uses | Record again. The [second attempt](revisions.md#performance--record-only-the-requested-instant-when-possible) records just the requested instant. |
| Session | Start or join a host, prepare a scratch drawing and define a preview operation | Run a new preview. The previous PNG survives even though that preview was discarded. |
| Requests | Declare a producer, a clock and how it answers a batch of local times | Change the producer revision. The editor must distinguish a fresh preview from a previously accepted delivery. |

Try J10 next. Even a system that answers every cover correctly can lose
the one pose the receiving artist needs. J15 changes the question again.
The old answer must remain available for a repeat export, even when the
active movie has changed.

## Read across

| Question | Values | Objects | Performance | Session | Requests |
| --- | --- | --- | --- | --- | --- |
| J03 · Who supplies frame 36? | [Formula](values.md#j03-ask-for-the-cover-first) | [Bound field](objects.md#j03-draw-an-instant) | [Take](performance.md#j03-request-the-cover-first) | [Preview](session.md#j03-draw-one-instant-of-a-moving-wave) | [Producer](requests.md#j03-a-producer-can-receive-sparse-requests) |
| J05 · What stays put? | [A number](values.md#j05-what-moves-when-the-formula-changes) | [Sampled origin](objects.md#j05-follow-and-measure) | [Measurement](performance.md#j05-track-and-stamp) | [Copied point](session.md#j05-keep-a-pointer-moving-and-a-pin-still) | [Input](requests.md#j05-the-author-controls-what-is-recomputed) |
| J10 · What survives handoff? | [Grid](values.md#j10-a-pose-is-a-table-of-values) | [Parts](objects.md#j10-add-and-move-a-view) | [Visited poses](performance.md#j10-add-a-view) | [Selections](session.md#j10-add-a-view-to-a-turning-head) | [Bundle](requests.md#j10-delivering-a-grid-is-easier-than-receiving-one) |
| J15 · Who can replace a shot? | [Caller](values.md#j15-rebuild-a-film-without-rerendering-the-walls) | [Operator](objects.md#j15-keep-the-approved-version-playable) | [Operator](performance.md#j15-keep-an-approved-cut-playable) | [Director](session.md#j15-finish-a-film-while-a-replacement-is-in-flight) | [Host](requests.md#j15-production-is-a-consumer-of-the-same-protocol) |

## Controls

A Python plotting library can already supply J01. An author comfortable
with XML can generate J02 and J04 directly. A table and ordinary arithmetic
cover much of J08–J11. Written index rows alone answer J13. The existing
[movie trial](../../scripted-sources-study.md#current-operation-tested)
establishes the narrow offline portion of J14. Count the labor each
proposal saves or introduces relative to the relevant route.

Each draft gives its own first assessment. “Met” means its author can
explain a route under its stated assumptions. It does not certify shipped
behavior. “Partial” preserves a named gap. “Blocked” identifies an absent
prerequisite. Compare assumptions and inspect the hardest step before
accepting any judgment. No previous Python editor API is assumed.
