# RFC 0017 — Which cut is the script editing?

**Problem definition · 17 December 2026.** Ratified for internal review
at the level of the question only. Targeting the wrong use and losing
an artist's undo step are observable failures. Whether authors need
another editor interface remains open. No API, binding, milestone or
change of ownership follows from this decision.

> When a script checks or changes an existing film, which revision must
> it see, which uses may change, and whose work and undo history must
> survive? Where does the simplest available method fall short?

[Production and session evidence](../sdk-harness/received-edits.md) ·
[Precedents](../research/video-editor/scripted-editing/index.md) ·
[Authored identity and revision](../ring-0.md#r01)

## “Change this arrow”

An artist moves a bend on a map, then points at the arrow and asks an
assistant to change its color. The artist wants to undo the color,
then reconsider the bend. The drawing appears twice in the cut.

The artist can already [send a comment from the picture](../../hosts/electron/README.md#comment-from-the-editor).
The [recipient](../../templates/blank/llms.txt#inspect-an-editor-comment)
can inspect the saved cut. The comment identifies a place to look.
It leaves open whether both arrows should change and where the artist
expects to undo the change.

In the [Route Card comparison](../sdk-harness/received-edits.md#same-file-different-undo)
the two edits produced **identical saved artwork** by two routes.
When the original session applied both changes, undo recovered each
earlier drawing in turn. When another session wrote the color, the
first reloaded the artwork and lost its earlier undo step. Both edits
had been saved. Nobody needed to read an unsaved draft for this
difference to matter.

The artist could also review a suggestion and apply it in the original
editor. The [Language Server Protocol](../research/video-editor/scripted-editing/index.md#who-applies-a-suggestion)
provides a precedent. The party that computes a change can leave the
decision to apply it with the document owner.

## Keep the booked spot

The producer asks for Double Cherry in the opening solo and a portrait
display. The six-second ad is already booked. Leave it alone.

The first cut and the ad share a drawing. A script can find the right
can, change its label, validate the result and still spoil the ad.
**Where the artist saw the can** and **where to change it** are
different questions. The next edit to the original label can reveal
an unintended link between cuts.

In [PIP!](../sdk-harness/pip.md#change-the-label-again) the receiving
author had the source. Separate artwork preserved the booked spot. A
later change to regular Cherry reached just that spot. Neither this
production nor [Stellar Parallax](../sdk-harness/stellar-parallax.md)
required participation in an artist's existing session.

The [scripted sources proposal](0015-scripted-sources.md) asks who
constructs a shot. Here the starting point is the accepted cut.
Rebuilding is a fair comparison only if it preserves the work the
artist wants to keep, including revisions made since generation.

## Four requests that sound like “edit this”

| Direction | What has to be true | Simplest comparison |
| --- | --- | --- |
| “Check the label in the delivered portrait.” | The answer describes that entry, its fonts and the specified frame. | Inspect or render the saved project. A report can be enough. |
| “Delay the second wave in the file I sent you.” | The wave still exists, the other gestures survive, and a changed target is detected. | Rebuild from authoritative source or make a checked edit to the received file. |
| “Try a new bend in the route. Show both shots before I decide.” | Both pictures come from the same candidate. The original can be recovered. | A disposable copy or a private editing session can hold the candidate. |
| “Use my unsaved bend. If I accept your change, let me undo it here.” | The artist's pending work survives and the change belongs to that artist's history. | A snapshot may suffice for review. Applying the change in that history requires the cooperation of its owner. |

The last request is hypothetical. In a [second Route Card control](../sdk-harness/received-edits.md#two-drafts-of-one-file)
two sessions opened the same files. At the same frame, both at revision
1, one placed the arrow at x = 422.125 and the other at x = 438.041.
A guide at x = 430 would give opposite answers. Opening the project
again cannot determine which answer the artist wants. Sending the artist
a proposed change to apply themselves might still meet the brief.

## What a cursor leaves undecided

“Cursor” could mean a playhead, a [query or a reference](../research/video-editor/scripted-editing/index.md#a-list-a-handle-and-a-query).
Each leaves part of the direction unresolved.

- **Time.** Sampling two shots need not move anyone's playhead.
- **Identity.** In [Wren](../sdk-harness/film-animation.md#select-the-second-wave)
  an inserted action left a numeric address valid. The script retimed
  the idle instead of the wave. Both actions had the same start times.
  Looking up the wave by name and checking its starts worked. If a
  replacement reuses both facts, the author's intent is still needed.
- **Scope.** Choosing the second use of shared artwork can still change
  both uses. A genuinely independent change may require different
  artwork or timing. Better navigation alone cannot express that choice.
- **Authority.** Seeing a picture, making a private candidate, writing
  saved files and participating in someone else's undo history confer
  different powers. A script that can inspect a draft need never acquire
  permission to publish it.

## When would the answer change?

**Keep the existing route** when the author can achieve the revision
and verify what stayed put with ordinary source, a checked edit or
existing commands. If the obstacle is finding those commands, a worked
example may resolve it. An editor in another language shows that the
interaction is possible. It tells us little about demand.

**Name a narrower problem** when the missing fact is specific. Measuring
a line with a delivered font before placing it is a
[measurement question](../sdk-harness/film-toolkit.md#the-printed-label).
Moving one overlapping blink on one copy without changing shared
artwork is a [timing and representation question](../sdk-harness/film-toolkit.md#one-blink).
Neither requires an artist to have an editor open.

**Consider shared tooling** when independent authors repeatedly have to
reconstruct the same safety checks or lose work despite the best
ordinary alternative. A technically possible workaround can still fail
on usability. Identify the repeated decision, cost or failure and what
the simpler example left unresolved.

**Consider participation in an existing edit** when the brief depends on
facts held by that owner or on an effect in that history. What would go
wrong if the artist supplied a snapshot and reviewed a proposed change?
An answer that survives that comparison would establish a reason for
host participation. It would still leave the programming model and
implementation language open.

[Open decision](../todos/editor.md#scripts-and-the-working-edit)
