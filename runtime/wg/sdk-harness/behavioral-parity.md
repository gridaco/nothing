# What would Python and JavaScript parity mean?

**17 December 2026 · Internal regression cases** · [Review and decisions](authoring-review.md)
· [Bird and slide results](paired-spike.md#coverage-and-limits)
· [Station and Lucky Cats results](paired-films.md)
· [Consumer examples](paired-authoring.md) · [Implementation alternatives](authoring-core.md)

The [M14A capability matrix](../../../sdk/parity/capabilities.md) sets
the current targets. The cases below define how to judge shared edits.

A parity claim names a **profile, versions and operations**. It means
each installed SDK can make the promised edit, preserve the rest of
the film and recover from the specified mistakes. It does not guarantee
the absence of defects. A shared implementation can give both callers
the same wrong answer.

The [Python inventory](../../../sdk/python/parity/coverage.txt) records
747 Level 1 and 26 approved Level 2 structural observations, including
automatic output. Three [previous gaps](release-profile.md#what-escaped-the-count)
survived a full count. The [Python trials](ergonomics.md) and
[received bird](inspection.md#what-can-this-bird-do) supply controls.
The [private TS writer](paired-spike.md) exercised the linked birds,
retiming and selected boundary cases against Python. A
[second trial](paired-films.md) exercised known shot checks, individual
key replacement and composition ownership. The [keyed blink](authoring-review.md#one-name-two-controls)
completed B6. The tables below define the 18 expectations. The
[additional timing regression](authoring-review.md#saved-parameter-timing)
checks the reader independently of the two writers.

## How to judge the same revision

Write the expected edit and a way to detect a broken one before
implementing either side. Give each author the same starting artwork
and brief. Exercise the installed public calls in Python and plain JS.
Also check the TypeScript declarations against valid and invalid calls.
The TypeScript compiler supplies evidence about discovery and types,
while plain JS supplies evidence about runtime behavior.

For each case keep the input revisions, owner and clock, original take,
failed request, observed failure stage, repair, changed and protected
fields, reader result and decisive samples. Judge each writer against
the expected outcome independently before comparing writers. The
[Arrow integration tests](https://arrow.apache.org/docs/format/Integration.html)
illustrate how to separate test data and producer/consumer combinations.
Here both writers deliver to an NCF reader. Neither needs to import the
other's live handles or reopen arbitrary NCF as a mutable builder.

| Boundary | Compare | Allow to differ |
| --- | --- | --- |
| Local call | Correct owner, accepted values, error category, offending input, useful repair and resulting state | Keyword syntax, map lookup conventions, exception class and prose |
| Snapshot | Same writer preserves earlier bytes after further edits, failed edits and changes to caller-owned inputs or results | Representation of a byte buffer or file map |
| Between writers | Parsed owners, paint and play order, control names, links, units, exact time, intended omissions and editable relations | XML attribute order, harmless formatting and equivalent scalar spellings |
| Receiver | A fresh reader checks the saved project and samples the expected poses, ownership and boundaries, including a cold seek and a repeat | Renderer-specific tolerances agreed for the case before running it |

Keep significant text whitespace. Compare input assignments by named
control and kind. Never sort child nodes to make a comparison pass.
Do not collapse a missing value into a default, zero into a clear, a
frame into seconds or two distinct handles into one. An alternate
writer can choose different incidental IDs only if every reference
still points to the intended owner and no user-supplied name changes.

## The two birds

Use the [paired script](paired-authoring.md#let-the-second-bird-answer)
and the artist's [original drawing](../../../ncf/docs/media/bird-pair/bird-hop.nothing).
The eye track is a new direction. The [format example](../../../ncf/spec/performances.md#saved-performances)
holds the eye closed throughout.

| Case | Independent expectation |
| --- | --- |
| B1 · Discover | The source has 24 fps, action `hop` and unkeyed `blink` in [0, 1] with base 0. Reading the parent snapshot advertises neither. Changing the source later leaves the previous lookup intact. |
| B2 · Place twice | Two links to the same unchanged drawing, both [0, 48) with a zero source in-point. Right x = 208. The left has no performance. Approval gives only the right `hop.delay=6f`. |
| B3 · Reject and repair | Duplicate blink instants fail locally. The next snapshot matches approval. The same placement accepts values 0, 1, 0 at source frames 0, 8, 12. Repeat the bad edit and verify that the valid keys survive. Clearing that parameter alone restores approval. Clearing the delay too removes the empty performance. |
| B4 · Resolve a typo | Missing `wink` in a lookup cannot mutate the drawing. A known frozen shot with only `blink` rejects `wink` at the call. A raw link accepts the identifier and the native link check refuses it. Clear that exact spelling, check again and preserve `hop.delay`. |
| B5 · Check the right clock | On a raw file link in a 24 fps parent, key a parameter at 20f followed by 1/2s. Defer the comparison until the source rate is known. A 48 fps source accepts, 40 rejects equality, 24 rejects reversal. Repeat with a frozen shot in a composition matching each source rate. Those calls can settle the order immediately. [External reference tests](../../../sdk/python/tests/test_performance.py) and [shot clock](../../../sdk/python/src/nothing/edit.py) |
| B6 · Distinguish controls | Give an action and a parameter the same name. Setting and clearing either preserves the other. On a keyed source, holding the parameter at zero suppresses the keys. Clearing restores them. |

**Sample the change.** In the delay-only take, right frames 6 through
47 match the original six frames earlier. The two hops peak at frames
8 and 28 on the left, 14 and 34 on the right. At frame 8 the left is
56 units up, the right 14. In the blink revision the right eye closes
at 8 and opens by 12. Only the right half at frames 1–11 may differ
from the delayed take. Compare frame 8 again after seeking to 0.
[Existing placement controls](../../../sdk/python/tests/test_performance.py)

## Station and Lucky Cats

| Case | Wrong turn and repair | What must survive |
| --- | --- | --- |
| S1 · Shorter trip | Miss at 95f. Reject an edit addressed at 4s and point to 96f on the selected track. Set 96f to 300, then back to 400. | Only that key changes. At 96f the train and 07 move from screen x 1080 to 970. Restoring 400 reproduces the original within each writer. |
| S2 · Pin the ticket | Rebuild the shorter trip with both parts of 07 at route-local x 200. Leaving it fixed to the screen fails. | At frames 24 and 96 the ticket moves 840 → 860 under the zoom. The train travels 240 → 970. Title and captions stay put. |
| S3 · Same address twice | Add two overlapping tracks on one property with the same keys. Reject an ambiguous property edit. Revise each returned track at frame 6 independently to 3 and 4. | The first track keeps its explicit repeat of one, the other its omission. No edit crosses scene owners. [Equal-start track test](../../../sdk/python/tests/test_animation.py) |
| C1 · One wave | Preserve the 45 placements. Clear the 15 middle delays. As a separate targeting check, put a one-frame delay on one opening placement and ensure the same revision leaves it in place. | Fourteen nonzero wave delays disappear from `main.nothing`. Keep blinks, twitches, windows, in-points, paint order and all shot bytes. Check 39, 40, 54, 95, 96 and 54 again. Frame 54 changes, the opening and finale do not. |

At the project boundary also retain the timeline, markers and thumbnail
from the [full cat example](../../../sdk/python/examples/_lucky_stage.py).
The caller adds those to the file map. `Composition.files()` by itself
supplies the main drawing and shots. The [previous comparison](ergonomics.md)
is evidence for these briefs in Python.

## The second play

[Two passes of a slide](paired-authoring.md#fit-the-second-play-exactly)
at 24 fps give an exact acceptance boundary. Compute it from the
[local time rule](../../../ncf/spec/performances.md#local-time) and
[fade envelope](../../../ncf/spec/performances.md#priority-and-transitions)
independently of either builder.

- **T1 · Accept equality.** Beginning at frame 12, the second play spans
  `12 × 2 ÷ (3/2) = 16` frames. Entry and exit occupy `10 + 24/4 = 16`.
  Accept [12, 28). A [previous JS arithmetic probe](shared-sdk.md#what-parity-can-guarantee)
  falsely exceeded this boundary after converting to floating seconds.
- **T2 · Reject the complete change.** Moving the start to 1s and
  changing the rate to 2 leaves twelve frames for sixteen frames of
  fades. No field can change. The start still reads 1/2s. Changing only
  the play's fill to `freeze` also fails because its exit fade is nonzero.
- **T3 · Repair on the same handle.** Set start 1s, rate 2, explicit
  repeat 1, entry 6f, explicit exit 0f and frozen fill together. Preserve
  both explicit values, the first play, original approval and local
  track. Compare a fresh construction with the repaired result.

The base x is zero. Within a pass at local frame q the track gives
`5 + 40 × q / 12`. Blend it against zero with one envelope across
both passes. These values are **derived expectations** for the group
translation. Add 10 for the dot's center in the paired examples.

| Take | Scene frames, in order | Expected x |
| --- | --- | --- |
| T1 and after each refusal | 12, 16, 20, 22, 25, 28, 20 | 0, 10, 4, 15, 15, 0, 4 |
| T3 | 24, 27, 30, 27 | 0, 12.5, 0, 12.5 |

At 20 the second pass restarts at x 5 with influence 0.8. At 30 the
repaired play freezes at local frame 12, where its **track** has
released. Holding x 45 there is a bug. At these two instants the dot
should be centered at 14 and 10 respectively. Compare with static
dots placed at the expected centers. The original Python unit test
uses an empty group whose render alone cannot expose this error.

## Catch errors at the language boundary

| Case | Acceptance test |
| --- | --- |
| V1 · Exact instants | At 30000/1001 fps reject adjacent keys at frame 1 and 1001/30000 s as coincident. Accept the second instant plus 10⁻³⁰ s. Preserve that rational on disk. Accept 2/4s as the address of a 1/2s key. [Nested property precision test](../../../sdk/python/tests/test_animation.py) |
| V2 · Conversion | Reject a boolean frame, 0.5f, 2³²f, a nonpositive denominator and a nonfinite coordinate before narrowing. A JS unsafe integer supplied as a number must fail. Accept the exact large ratio through integer pairs. Python rejects a float frame even if integral. JS cannot distinguish 1 from 1.0. |
| V3 · Omission | Omitting a retime field preserves it. Clearing a delay with zero removes the assignment. Writing `fadeOut: 0` records an explicit zero. A missing JS parameter value cannot erase the previous take. |
| V4 · Ownership | Change the caller's key list after assignment. Overwrite a returned JS byte buffer or clear a file map. Read the same snapshot again and capture another. Neither the earlier take nor the working scene changes. A foreign scene handle must be refused. |
| V5 · Incomplete draft | Declare an action without a play. Declaration succeeds, capture fails and names the action. Add its first play on the retained handle and capture successfully. The previous approved drawing is unchanged. [Action declaration test](../../../sdk/python/tests/test_actions.py) |

## What blocks a claim

1. Pin the Nothing SDK release line, NCF profile and revision, reader build,
   case revision and claimed host targets. Track Python, JS runtime and
   TypeScript declarations separately. Record binding or core versions
   if present. Keep [the existing version policy](compatibility.md).
2. Compare the full supported inventory with each installed writer's
   observed coverage. Map each claimed authoring operation to public
   calls and the relevant independent cases. A changed field, choice,
   unit, default or semantic rule reopens the affected cases. Review
   format prose and conformance changes even when the inventory is flat.
3. Record **pass, fail, missing or skipped** per required check, with
   evidence. Missing mappings, unimplemented operations, skips, stale
   results and failures block the matching claim. Explicitly excluded
   trials stay visible outside the denominator. Narrowing a claim
   requires an explicit scope review.
4. Reopen with the named reader, including malformed controls that a
   correct builder would never emit. Compare expected poses separately.
   Keep a passing script from the prior supported build for upgrade and
   rollback. If both wrappers share Rust, retain expectations derived
   outside that core. Rerun all affected consumers on shared changes.

These cases cover selected authoring behavior. They cannot certify the
rest of NCF, editor history, all renderer targets or the [M8 artist handoff](milestones.md#next-decisions).
