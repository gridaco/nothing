# What changes in the next private SDK?

**M12G · 18 December 2026 · Internal design decision against libnothing 0.9.9.dev21**
· [Review index](../../../sdk/python/harness/surface.md) · [Milestones](milestones.md#next-decisions)
· [Six questions](design.md#six-decisions-for-every-proposal)

**Close M12. Start M13 with the risk of editing the wrong clock.**
Keep the explicit scene, the live handle an author kept and the frozen
drawing they handed off. Narrow the operations on a returned track.
Keep the short calls for ordinary drawing. Give a move, a crop and a
slip distinct names. Make a rejected edit safe to retry.

This is a decision for private implementation. Dev21 exhibited the
[M12A failures](authoring-handles.md#where-the-current-calls-mislead).
[M13A](authoring-handles.md#m13a-results) addresses them in dev24.
[M13B](placement-time.md#m13b-results) checks the placement edits on dev25.
[M13C](discovery-inputs.md#m13c-results) separates batch inputs from
streams on dev27. [M13D](measurement.md#m13d-results) preserves the draft
after a refused measured draw on dev28. [M13E](delivery-review.md#m13e-results)
keeps the cover on retry and rechecks a received edit on dev29.
[M13F](library-helpers.md#m13f-results) protects caption breaks and
rehearses shared animation edits on dev30. See [M13 results](#m13-results).
A trial below needs a comparison before it becomes a default. No new
primitive, file syntax, reader behavior or public support claim follows.

## What the index covers

On dev21 the [M9 survey](completeness.md#what-the-wheel-exposes) found
32 exports, including two paint aliases, and 130 distinct callables
with resolved signatures, three with overloads. The 195 member names occur **680 times
on 59 types**. For example, `mask` can start a builder or refer to the
source of a completed stack. Two more results have no public members,
a paint value and a morph spring input. Keep both in the review.

The [portable check](../../../sdk/python/harness/test_surface.py) expands
each group of receiver names and requires exactly one entry per export
and member, including inherited ones. It caught a missing Boolean text
operand, a missing path binding and three placements incorrectly given
mesh clipping. It follows the first annotated route to each type.
A route may change when a producer changes. Review the new route and
the old callers together. The check cannot see changed defaults, every
runtime restriction, undisclosed methods or a wrong picture. Keep
[format coverage](../../../sdk/python/parity/README.md), consumer revisions
and reader comparisons separate.

## Values and live edits

Keep `import nothing as n` from `libnothing`. Keep four root entries.

- `n.Scene` owns the draft. Draw on the intended parent. `scene.freeze()`
  captures one revision. `n.Drawing(scene)` also captures it. Raw bytes
  are invalid there. `drawing.ncf()` includes references to external
  assets. A later asset replacement can still change the picture.
- `n.Source` stores a caller's function. Calling `source.sample(t)`
  invokes that function directly. `source.request(frames=...)` checks
  the **whole** batch against the exact half-open span before calling
  it in order, including repeats. At 24 fps for one second, `[0, 24]`
  failed before sampling. User code owns its effects after a valid request.
- `n.render` asks Nothing for standalone pictures. Use the real entry for
  a project font, reference or timeline claim. Keep
  [editing received files](../../../sdk/python/README.md) under `from nothing.editor import Project` as of dev22.

Keep the nine authoring and delivery modules alongside `editor`. `animation` holds exact seconds and easing,
`paint` supplies values, `edit` assembles drawings, `timeline` writes
the project index, `delivery` handles handoff, and `typography` connects
to measurement. `recipes`, `timing` and `exposure` stay optional Python
libraries. Keep returned classes private. No second namespace for
handles, global drawing state, cursor or new binding is needed for these
edits. Keep the [language and component questions](shared-sdk.md) separate.

Use a property to create motion, a retained track to revise one key,
and `play.start` or `play.retime(...)` to move one performance.
`play.start` is a specific writable field. Assignment to `rect.width`
is unsupported and can leak an implementation-specific Python error.
Teach the actual operations on the returned object. Avoid advertising
assignment as a general setter. Preserve the
[distinction between exact units](placement-time.md#the-half-frame).

## One paint, two uses

A recipe can return one ramp to several drawing parents. A subsequent
stop edit belongs to **one application**. On dev21, the four specialized
gradient calls matched `paint.gradient` with the corresponding geometry.
Use the latter when a held switch needs geometry for several modes.
A circle, stroke, span and second scene reused one value. Revising the
stroke stop from .62 to .71 and back left the others unchanged.

`stroke.color` and `span.fill` address **local slot zero** and require
it to hold a solid. With red below opaque white, changing red succeeded and
the picture stayed white. Selecting `paints[1].color` changed the
intended frames. A gradient at zero blocked the shorthand even when
the upper layer was solid. For an inherited span use `add_paint` to
supply a local layer. Never search for a visible solid.

In a local probe, all 85 selected property and receiver pairs accepted
a hold and retry. 55 accepted a local morph target and refused the
wrong owner. All 85 refused direct action binding. The probe excluded
eligible whole-object transforms. Keep capability checks on the actual
receiver. An inherited corner admitted a key but needed an explicit
base for a morph. Keep omission distinct from zero. Even `blur(0)`
isolated a pass-through group and changed the frost behind it.

The [brush switch](../../../sdk/python/harness/graphics_limits.py) releases
a width profile at frame 6 and switches from stretch to scatter there.
Both readers matched static references. Switching at 5 passed `nothing check`
but failed only at 5. Repairing the switch restored the drawing and a
reversed taper left the marks alone. Require spacing for scatter. Keep
the two tracks independent. A valid suffixless SVG brush worked where
`paint.image` required a recognized suffix. Broken SVG ink froze but
failed in both readers. Keep resource decoding with the reader.

## When the contour closes

Use `M12 12 H60 V60 H12` and the same path with `Z` on a 24 fps scene.
Hold the open form from 0 and closed from 6. Hold stroke start at .75,
end at 1 then 1.25 at frame 6. With an open base the writer refused
that last end at insertion and replacement. A marker could take the
same along track. With a closed base the writer saved both holds.

`nothing check` opened the saved drawing. Strict Nothing and standalone preview
refused frame 5 on the future 1.25 key while the sampled path was open.
Frames 6 and 7 matched the closed control. Seeking back failed again.
Reversing the shape switch moved the failure to the open samples.
Keep [the scope of the range check](../../../ncf/spec/contour-trim.md#coverage)
with the format and reader owners. Avoid loosening the writer from the
marker result or forbidding every path switch.

For now place two paths with opposing held opacity. Give the open stroke
end 1 and the closed stroke 1.25. Move the switch to 7 and change only
the closed end to 1.125. Both readers matched static controls before
and after, including backward seeks, with and without an attached marker.
The workaround duplicates geometry, stroke and marker edits.

## One rig, nine revisions

An authored flag combined two nested grids, a skin binding, a pose,
constraints, a spring and two plays. Rebind base to tip, change one
morph stop, revise a frame-6 grid corner, move a pose part, change its
fade, revise follow mix, correct an IK key, lower a morph peak and
retime only the second play from 36 to 42 frames at double speed.
A triple-speed request left four frames for two three-frame fades.
It failed. The first play stayed at 12. Across 25 refusals the previous
bytes survived. The retake matched fresh construction and a repeat.
This was a writer comparison. Keep [played rig cases](../../../sdk/python/parity/test_pictures.py)
for native motion.

Keep `set_weight` and `set_mix` for underlying values, `target(...).set`
for the selected stop, `set_key` for a key, `rebind` for the skin and
`set_parts` and `set_fade` for one pose. `controls` reports declarations
an outside placement can direct. A driven spring weight stayed private.
A live play cannot grant a [received override](received-artwork.md#direct-one-blink).

Runtime retiming accepted a new unit. Strict mypy rejected four
cross-unit writes when it inferred only the original unit. A caller
starting with a frame-or-seconds choice kept both types and ran with
both choices. Preserve narrow reads for existing callers. Test mixed
writes separately before widening any result type. In diagnostics,
give the zero-based weight index (dev21 calls index 3 “point 4”) and
explain which properties can bind to an action. A shape's translation
and width differ here.

## The two mask owners

`film.masked(path)` isolates one stack behind a closed path. Close
each drawn subpath. `film.matte(shot, ...)` gives the stack a timed
alpha or luminance source. `stack.mask` addresses the path or that
placement respectively. A failed last child left the successful
stack in place. Retry on the same stack with the same `Shot`. An
equal new shot with the registered name caused a conflict.

Three twelve-frame shots under a timed matte used two eight-frame
dissolves. The middle [12,24) from head 6 became [8,28) from head 2.
A 14-frame second ramp lacked one source frame. An 18-frame one
crossed the other ramp. Both refusals preserved the edit. A direct
construction with overlapping sequences and incoming opacity matched
the parent tree apart from explicit identity transforms. All four
source files were byte-identical.

With one ramp remaining, an earlier opacity handle, transform, filter
and pending mask still refused changes. After removing both, the
pending mask could finish. Independent performance direction worked.
Carry [the same two-sided guard](placement-time.md#both-sides-of-a-cut)
to proposed timing edits. Preserve caller-managed reconstruction for
a multi-call revision.

Two overlapping red and white shots gave white on top despite higher
static order on red. A named group **inside the linked shot** did not
activate parent sorting. Holding the red placement's order at 1 then
−1 at frame 3 produced red, red, white, white, red at 0, 2, 3, 4, 2
in both readers. Teach [the owning document rule](../../../ncf/spec/draw-order.md#the-order-attribute).
Never inject rig syntax or reorder source calls silently.

## Six decisions

These are the remaining families after [A–F](#m13-order). Keep means
retain in the private comparison. The judgments here use engineering
controls. Fresh author prediction and artistic acceptance remain open.

| Job without the tool | Private decision | Owner | Name | Revision and recovery | Neighbour and reason to reconsider |
| --- | --- | --- | --- | --- | --- |
| Rebuild a draft or copy XML to hand it off | Keep explicit captures and requests | Python draft and caller's producer | `freeze`, `ncf`, `request` | Keep an earlier revision and retry a batch before any sample | Keep rendering separate. Reopen for a revision the author cannot reproduce. |
| Repeat a ramp and calculate the affected slot | Keep reusable inputs and local edits | Writer for identity, renderer for visibility | `Paint`, `Fill`, `paints[i]` | Retain one stop and restore only it | Teach slot zero. Reconsider shorthand if authors still target the wrong layer. |
| Duplicate the stroke or redraw the filtered silhouette | Keep independent channels and ordered effects | Writer, NCF and sampled reader | `brush`, `widths`, `type`, `blur` | Repair the one-frame conflict and reverse the taper | Preserve zero filters. Require a lost legal picture before combining channels. |
| Rebuild the flag from its recipe | Keep targeted operations and one play handle | Writer for references, evaluator for solved motion | `rebind`, `set_mix`, `retime` | Fix the short play and retain all other controls | Defer a general rig editor. Reopen for an independently demonstrated missing live edit. |
| Assemble overlaps, masks and reference checks by hand | Keep checked stacks on trial | `nothing.edit` over NCF composition | `masked`, `matte`, `dissolve` | Repair one child and test both neighbours | Keep shared art distinct from a live sibling read. Withdraw the helper if direct placement protects both sides as reliably. |

Leave the [seven open relationships](foundation.md#seven-open-relationships)
with their named owners. Keep cross-language parity behavioral. Defer
a JS authoring package, shared Rust writer, JSX runtime, live scripting
host and format-level parameters. The comparisons here need none of them.

## Failure and recovery

For M13 use ordinary Python exceptions. Decide by what the caller
can correct. Preserve native detail and existing filesystem errors.

| Condition | Contract for the revised calls |
| --- | --- |
| Wrong representation | `TypeError` for a track as a property, an unsupported wrapper, a Boolean or float in an integer frame slot. Ordinary missing methods can raise `AttributeError`. |
| Right representation, invalid edit | `ValueError` for the wrong owner, a stale write, invalid range, bad count, ordering, overlap, insufficient handles or an inexact frame conversion. Keep exact seconds when between frames. |
| Failed native command or malformed native reply | `RuntimeError` with context. Preserve the original diagnostic and identify the entry or sample where possible. |
| OS failure or producer exception | Keep the original exception. Validation cannot roll back external effects. |

Dev21 `beat("in", True)`, `wait(3.5)` and `during(..., start=True)`
raise `ValueError`. `Sheet` and ordinary key addresses use `TypeError`.
Dev27 uses the latter for unsupported frame kinds. See the split cases
in [timing](../../../sdk/python/tests/test_timing.py) and
[recipes](../../../sdk/python/tests/test_timing_recipes.py). Check
representation before range on an otherwise valid receiver. Callers
catching only `ValueError` for these inputs must add `TypeError` or
validate the input. Preserve integer range failures. No new exception
hierarchy or blanket translation of native diagnostics.

For a failed public mutation compare the old capture, current draft,
retained handles, corrected retry and one further edit. A successful
earlier call stays committed to the draft. Stage a separate candidate
when several calls must succeed together. Report field, zero-based
index, unit, relevant owner and a remedy when known.

## M13 order

Implement one private change at a time. Keep each trial removable.
The linked decisions include the old calls, alternatives and withdrawal
conditions. Update the installed help, examples, tests and review index
with the producing operation.

| Step | Apply | Trial separately or leave out |
| --- | --- | --- |
| A · [Live edits](authoring-handles.md#m13-migration-and-checks) | Return an edit-only track in Python and its hints. Keep `set_key` on a property with one ordinary channel. Require the saved track for action edits. Refuse displaced mask writes including through old handles. | Trial read-only `group.fps` as an exact fraction or `None` on unfinished, inline and borrowed groups. No traversal. |
| B · [Placement](placement-time.md#m13-migration-and-checks) | Give rows and sequences `crop`, `move`, `slip` and `replace_window`. Preserve `row.trim`. Refuse the ambiguous old sequence call before mutation with migration guidance. | Trial replacement first on a borrowed checked shot and timed matte. Compare the three smaller edits with supplying the retained inputs. Guard both sides of the cut. |
| C · [Discovery](discovery-inputs.md#m13-migration-and-checks) | Repair representation errors, indexed help and frame exceptions. Capture reusable inputs once. Refuse iterator hybrids before reading. Preserve working prebound lists and rerun the typed caller. | Keep the static hint gap visible. Repeat the guide and method-only studies. Avoid widening all containers. |
| D · [Measurement](measurement.md#m13-migration-and-checks) and drawing | Refuse an ineligible measured draw before publishing any group. Correct the guide on contour hosts, fractional scene sizes, local solid slots, brush conflicts, rig eligibility, parent order and matte options. `matte` omits `gain` and `order` at construction. | Recheck bound faces and route distances. Keep playback limits separate. Do not change accepted files to match prose. |
| E · [Delivery](delivery-review.md#m13-migration-and-checks) | Require mappings and reusable `also`, preserve cover order and retry in a fresh destination. | Trial `report.definition_ids` from the same native reply and `nothing.delivery.verify` from trusted saved entries and hashes in another process. Keep bake and replacement policy local. |
| F · [Libraries](library-helpers.md#m13-migration-and-checks) | Preserve group and span returns and primary ordered streams. Require reusable `break_before` IDs before reading words. Teach retaining a track before sharing. | Keep one visibility interval on trial. No extra return pair, scheduler or transcription layer. |

The pre-migration scan under `../../../sdk/python/` included the M12B
harness. Of 24 direct `trim` calls, eight are rows and sixteen are
sequences, including invalid-input cases. Migrate by intent, including
[Station](../../../sdk/python/experiments/station_recut/test_cut.py),
[Lift](../../../sdk/python/examples/lift.py) and the
[window checks](../../../sdk/python/harness/test_windows.py). The
[starter](../../../sdk/python/src/nothing/_example.py) also prints an
example outside that count.
A duration-only patch now needs the old head and start. Outside scripts,
aliases and documentation require separate review.

## Comparison and rollback

Keep private dev21 installed separately with its matching callers and
controls. The local comparison wheel has SHA-256
`9003281ef93939113ea7eaccadef6df8d5cc67d5ea4f9852b7d6eb3d6810755e`.
Use the [Nothing version policy](../../RELEASING.md#libnothing-and-the-runtime-version)
for the next private build. Compare earlier calls unchanged first,
then the migrated calls, old files, exact addresses, refusals, retries
and pictures. Reinstall the saved wheel **and restore its caller and
index versions** in a fresh environment to isolate a regression.
Keep dev20 for the [M8 handoff](artist-handoff.md#artist-session).

On dev21 the [portable suite](../../../sdk/python/harness/README.md)
passed 36 cases, 247 package tests and the survey per CPython 3.11–3.15.
On 3.13 the combined harness passed 73 Python cases including the portable
set, plus two Rust motion tests. Separately, 67 parity, 88 example and
27 editor tests passed. Counts overlap. Strict Nothing checks ran on Apple
silicon. Standalone NCF preview used independent references. The
[nine-stop Metal crash](authoring-playback.md#the-nine-stop-ramp)
remains open. Only the previewer rendered the nine-stop control here.

The private TypeScript replay passed 12 package tests and the
[18 paired behaviors](authoring-review.md#decisions-by-case) against
dev21, including the 45 placements and their restored edits. The extra
[saved timing comparison](authoring-review.md#saved-parameter-timing)
kept the eye open at 12 and closed at 13 for the slightly later cue.
Keep the larger probes and pictures local. Repeat the comparisons on
the consolidated build before [M14](milestones.md#next-decisions).
The artist session on another Mac is optional. M15 decides public
support. No package was published.

## M13 results

**18 December 2026 · Private consolidation through dev30.** All six
steps have a comparison, a recovery case and an installed build. The
[library results](library-helpers.md#m13f-results) identify the dev30
archives. Preserve dev29 for the latest migration and dev20 for the
artist handoff.

The [index](../../../sdk/python/harness/surface.md) accounts for 36
exports, 709 member occurrences on 62 types and two additional results
with no public members. The survey checked 149 distinct callables,
seven with overloads. The only signature change since dev29 narrows
the break list. The same signatures can still behave differently. Direct
sets and mapping wrappers now fail for word and exposure streams.
The [numeric refusal](#failure-and-recovery) has agreed across helper
modules since dev27.

- Each installed CPython 3.11–3.15 wheel passed 300 package tests,
  39 portable cases and four paired checks. Strict mypy passed on
  the package, the installed route and a caller of all nine library
  helpers reviewed in M12F.
- On Apple silicon, CPython 3.13 passed 79 combined cases
  including the portable set, two Rust motion tests, 73 parity checks
  and 88 example checks. The run included standalone preview and
  [native edits through `nothing.editor`](../../../sdk/python/parity/test_authoring.py).
- The JS checkout and locally packed module passed strict TypeScript
  and 27 tests each. Both writers reproduced their own 61 dev29 inputs.
  The [18 authoring comparisons](authoring-review.md#decisions-by-case)
  and saved parameter timing regression passed again with Node 24.

The [promotion review](promotion-review.md) compares the consolidated
build against both productions and new work. The [nine-stop Metal repair](../../../sdk/parity/semantics.md#regression-results)
passed its isolated check. The [cold seek after an overwrite](delivery-review.md#which-replacement-wins)
remains open. Public support and publication are separate decisions.
