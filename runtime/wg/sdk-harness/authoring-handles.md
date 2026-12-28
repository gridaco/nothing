# Which clock does this handle edit?

**M12A · 18 December 2026 · Internal API decision against private dev21**
· [Milestones](milestones.md) · [Six questions](design.md#six-decisions-for-every-proposal)
· [M11 evidence](foundation.md) · [Development harness](../../../sdk/python/harness/README.md)

**Keep the live draft. Separate a property from the track it creates.**
A property selects where to add motion. A returned track revises one
contribution. A play revises one occurrence of a gesture. A frozen
drawing retains the result of earlier work. Preserve these distinctions
even if the receiving language spells the calls differently.

This first pass covers the live authoring rules shared by the
[returned handles](completeness.md#returned-handles-and-primitives).
It does not ratify each paint, rig or placement operation. The
[closing review](api-review.md) covered the other exported families.

| Decision for the private SDK | Scope |
| --- | --- |
| Keep | Explicit parent, retained handles, `Scene.freeze()`, `Drawing.ncf()`, exact authored addresses and a refusal that leaves the next edit possible. |
| Redesign in M13 | Return an edit-only track. Reject implicit edits of action keys through the bare property. Refuse further writes on a superseded mask builder, including through previously returned handles. |
| Trial in M13 | Read the actual local rate on a borrowed group as `group.fps`. Test it before considering more receivers. |
| Keep local | Validate a particular helper's inputs, retain its handles, rebuild a whole candidate when several calls must succeed together. |
| Defer | Public handle classes, owner traversal, a global clock, draft cloning, arbitrary transactions, a second validation API and new exception classes. |

Dev21 remains the comparison build. [M13A](#m13a-results) implements
the stricter refusals and the rate trial in dev24. The sections below
record the original comparison. Reader behavior and NCF stay unchanged.

## Move the light twice

At 24 fps the recording light rests at x = 24. It hops to 120 and back.
It plays at 24 and 48. Change the peak of both hops. Then delay only the
second hop. The following calls work today.

```python
from nothing import Scene

page = Scene(160, 90, fps=24)
lamp = page.group(at=(24, 45))
lamp.circle(at=(0, 0), r=6, fill="red")
hop = page.action("hop", duration=12)
bounce = hop.linear(lamp.x, [(0, 24), (6, 120), (12, 24)])
hop.play(start=24)
again = hop.play(start=48)

original = page.freeze()
bounce.set_key(frame=6, value=72)  # Both peaks
again.retime(start=54)             # Only the return
revised = page.freeze()
```

### Where the current calls mislead

Start each row from the original. Use `keys = [(0, 60), (8, 50)]`.
The hold covers [0,8) on the clock selected by the author.

| One edit to the original | Scene frame 6 | 30 | 54 |
| --- | ---: | ---: | ---: |
| None | 24 | 120 | 120 |
| `lamp.x.set_key(frame=6, value=72)` | 24 | 72 | 72 |
| `bounce.hold(keys, overlap=True)` | 60 | 120 | 120 |
| `lamp.x.hold(keys, overlap=True)` | 60 | 120 | 120 |
| `hop.hold(lamp.x, keys, overlap=True)` | 24 | 60 | 60 |

The first surprising edit crosses from a bare property to an action.
The second crosses back. Both serialize, pass validation and paint.
In the TypeScript spike `lamp.x.setKey` also revised both peaks. Its
returned track already exposes only `setKey`. Plain JS refused a track
as an action target. Python accepted that substitution for a second
action with explicit overlap. The spike has no action hold operation.
The [previous 18 cases](authoring-review.md#decisions-by-case)
tested ambiguous selection with two tracks. A single local track
exposes a different mistake.

[Portable checks](../../../sdk/python/harness/test_handles.py) keep the
successful route and recovery. The [picture comparison](../../../sdk/python/harness/pictures.py)
checks both clocks against independently positioned lights, including
the frames around the peak, the release at 8 and backward seeks. After
the edit above with a scene hold, frames 30, 54 and 60 show x = 72,
24 and 72. A local hold covers both revised peaks.

### Receiver contract

| Receiver | May do | Must refuse or leave alone |
| --- | --- | --- |
| Scene, group or other drawing parent | Add a child under this parent in call order. Return its live handle. | Inferring the owner from equal bytes, names, rates or coordinates. No implicit reparenting. |
| Property such as `lamp.x` | Start a supported `hold`, `linear` or `animate` on its timeline. Pass an eligible property to an explicit action. Use `target` only where morphing is eligible. | Accidental duplicates, incompatible writers, wrong owner or timeline. Keep holds alone for discrete values. |
| `property.set_key` | Replace one value when there is exactly one ordinary track on that property's timeline. | Zero tracks, multiple tracks even if only one has that address, or a sole action track. For the last case, name the action and tell the author to keep the track returned when binding it. |
| Returned track | `set_key` on that contribution only. Preserve original address, adjacent interval constraints, easing, repeat, fill and declaration order. | Creating a sibling contribution, acting as a property or morph target, or silently editing the visible winner. |
| Action and play | Bind eligible properties in the same scene timeline. `play` returns one occurrence. Keep `start` and `retime` for that play. | A foreign scene or inline child even at the same rate. A rejected multi-field retime preserves all old fields. |
| Other retained edits | A morph target edits its own stop. Camera selection takes a camera from the scene. A pending mask acquires its one source on successful insertion. | Using a frozen drawing as a live owner or allowing a displaced builder to claim a successful write. |

Use a separate return type with a narrow public surface in both
annotations and runtime. Keep the class private. A type hint alone
would still permit the wrong call in Python. A removed track method
can fail by ordinary attribute lookup. Passing a track where a property
is required is a type error. Keep the existing `ValueError` for a
valid property in the wrong scope. Preserve the public
[editor import](../../../sdk/python/README.md) and the [separate owner of a
received revision](received-artwork.md#isolate-the-return).

**Why keep a shortcut at all?** The [brush guide](../../../sdk/python/README.md#light-a-ring-then-draw-it-on-experimental),
morph weights and the [borrowed word](../../../sdk/python/harness/test_composition.py)
use an ordinary property after an earlier call. `scene.cut` returns
nothing. Its single view track is accessible through `scene.view`.
After a second overlapping track the instruction to use the original
return value becomes impossible. For a planned overlap the following
construction reproduced both saved tracks exactly and allowed an
independent edit and restore.

```python
# Start with the same declared wide and close cameras in a fresh scene.
base = scene.view.hold([(0, wide), (12, close)], fill="freeze")
accent = scene.view.hold([(18, wide), (24, close)], overlap=True)
base.set_key(frame=12, value=wide)
```

Keep `cut` as the simple append call. For helpers that hide a track,
document the explicit construction before layering another track.
After losing the original selector, rebuild from the source recipe.
Never guess by key uniqueness or search every channel for a match.
The [M12F flash](library-helpers.md#what-to-return) reopened the return
shape after an unplanned overlap. Keep the simple recipe returns and
teach explicit tracks before handing off the child.

## Borrow a group without borrowing the wrong clock

An independent coding agent received the installed wheel and an
ordinary group. Before seeing help the author predicted `add_group`,
`add_circle`, `opacity.keyframe` and `group.fps` or `group.timeline`.
They found `group()`, `circle()` and the property methods and kept the
returned fade track. They initially tried importing the distribution
name. Keep `import nothing` prominent. We did not ask an artist to
choose names.

**First brief.** Light the first lamp at frame 6 and the second a
quarter second later. With no supplied rate the author placed an inline
sequence at frame 6, used local `seconds(1, 4)` and retained one shared
fade. Three rates preserved both addresses and the later value edit.
This works for a finite window. Adding a two-second placement also
affects the end of standalone playback.

**Withheld revision.** Keep the film end with the other art. Put the
lights in a direct child group. Start the fade at frame 6 and reach
full opacity at an absolute half second, when the second light turns
on. An unrelated unfinished action blocks freezing the timed scene.
Refuse a collision or reversal before inserting the child. Retry at
¾ s, then change only the fade endpoint to 0.8 after a freeze.

| Actual rate | First attempt | Direct retry without a check | First picture with both lights on the clean take |
| --- | --- | --- | ---: |
| 24 | Accepted | Unneeded | 12 |
| 24000/1001 | Accepted between frames | Unneeded | 12 |
| 12 | Equal instants | One stray group | 9 |
| 10 | Reversed instants | One stray group | 8 |
| Untimed | No animation | Two stray groups after two refusals | — |

The author predicted the partial insertion. Carrying the creator's rate
gave a clean result for every row. Supplying 24 for a 12 fps parent
reintroduced the extra group. We checked both lights before, at and
after the cues across 74 Nothing requests, including both endpoint values
and repeat seeks. The 24000/1001 cue cannot convert to an integer frame.
It remains a valid seconds key.

### Smallest clock read

Today the creator can pass `fps` explicitly. The comparison below
accepts only an ordinary group that permits circles and an exact
seconds endpoint. All other inputs are fixed. The caller keeps the
returned track for the next edit.

```python
from fractions import Fraction
from nothing.animation import seconds

def indicator(parent, *, fps, end=seconds(1, 2)):
    if fps is None or Fraction(6, fps) >= end.value:
        raise ValueError("Frame 6 must precede the end on a timed group")
    lights = parent.group()
    fade = lights.opacity.linear([(6, 0.25), (end, 1)], fill="freeze")
    for x, when in ((8, 6), (24, end)):
        dot = lights.circle(at=(x, 8), r=6, fill="#FF3459FF")
        dot.opacity.hold([(0, 0), (when, 1)], fill="freeze")
    return fade
```

**M13 trial.** Drop the separate `fps` argument and read
`fps = parent.fps` before the first check. On a group return its
positive exact `Fraction` or `None` for an untimed owner. Read-only,
even on a draft that cannot freeze. No mutation, I/O or traversal.
A local sketch supplied that value with the group and reproduced
the outside author's clean bytes and later edits. It did not test
a new SDK member. Require the real receiver to pass the same cases
without a separately supplied rate before promoting it.

The [meter](foundation.md#what-a-borrowed-handle-knows) and this
indicator require the actual rate. An `is_timed` flag gives the same
answer at 10, 12 and 24. A full `timeline` or `owner` would expose
unrelated work. A complete known scene already has
[control discovery](inspection.md#what-can-this-bird-do).
The producer review narrowed the request to groups. Keep live text,
span and other receivers out of this trial. A library adding to an
unknown text handle still needs a trusted owner, the installed recipe
or a refusal. [Last train](library-helpers.md#the-borrowed-clock)
found an existing fade sufficient for a frame-only highlight on the
same line. It still needs the real clock for mixed addresses.

**What a rate cannot settle.** An inline group inherits the rate and
has a different origin. At 12 fps a placement starting at parent
frame 20 with a ½ s in-point begins at local frame 6. Its local 6 and
½ s still collide. A linked drawing's parameter keys use that drawing's
rate. An unresolved link cannot use the enclosing rate as a substitute.
Keep [B5 and the precision regression](authoring-review.md#saved-parameter-timing).

An ordinary group and a group inside a warp can both run at 24 fps.
The latter accepted a nested group and then refused a shape. A rehearsal
on an ordinary canvas missed this. A scratch `deepcopy` rehearsal happened
to catch the warp and rate failures, but the SDK has no contract for
copying a live graph, retaining references or applying a copy back to
its owner. Use a known admissible parent or build a fresh candidate.
A rate read cannot make a series of independent calls atomic.

## When a refusal protects the next edit

The protected unit is **one SDK operation**. Check every fact the
operation owns before changing the live draft. On failure preserve the
old bytes, all previously valid handles and the result of a successful
retry. A new freeze cannot roll back a successful earlier insertion.

| First point where the fact is known | Required behavior and repair |
| --- | --- |
| Argument and address | Keep integer frames and `nothing.animation`'s `seconds` and `Spline`. Check exact increasing instants, keep the original units and reject a missing or ambiguous selector. Use `frame=` or `at=` exclusively. Keep hints local to an existing key on the selected track. |
| One mutation | Validate owner, eligibility, both neighboring intervals and all jointly changed fields before replacing anything. Preserve prebound input values by copying them. Correct one bad value or rate and retry on the same handles. |
| Pending builder | A rejected source leaves the owner unchanged and the builder usable. If another mask installs first, further writes through the losing builder or any of its mode handles must fail. Select the installed mask or rebuild. |
| Capture | An incomplete action, inline sequence or Boolean may be a valid intermediate draft. Refuse capture with the missing requirement. Complete it and freeze again. Old drawings keep their bytes. |
| Linked reader and playback | Distinguish deferred source validation, resource checks and sampled failures. A successful freeze cannot promise a particular reader or picture. Preserve the [M10F distinctions](authoring-playback.md#where-the-first-failure-occurs). |

**The stale mask counterexample.** Prepare two masks on the same group.
Key the first one's mode before adding a source. Install the second
one. Dev21 refuses the first one's source, yet its retained mode track
accepts `set_key` and its property accepts an overlapping hold. Neither
write can affect a future drawing. Check identity at the write, including
through handles obtained before installation. Simply forbidding pending
mode keys would remove valid preparation and retry. Keep the
[working control](../../../sdk/python/harness/test_handles.py) and add
the new refusals with the producer change in
[the mask tests](../../../sdk/python/tests/test_drawables.py).

**Collection inputs.** Keep the dev21 list or tuple rule for keys,
per-interval easing, points and stops. Refuse unsupported containers
without consuming an iterator. Short or misordered tracks need a
different correction. Preserve `Source.request`'s wider ordered
sequence rule. In strict mypy 1.18.2, the current key hint accepted a
prebound integer pair list and `UserList`. Replacing `Sequence` with
`list[tuple[int, float]] | tuple[tuple[int, float], ...]` rejected
both. A bounded type variable worked for this scalar example.
Carry the signature comparison to discovery for mixed seconds, list
pairs, paths and discrete values. Do not narrow one scalar signature
at the expense of the other owners. Runtime checks still own ranges,
booleans, eligibility and state.

## Six decisions

Apply the [six questions](design.md#six-decisions-for-every-proposal)
to each contract. **Use** includes the revision or repair. The final
column gives the condition for changing course.

| Contract | Without it | Ship internally | Owner | Name | Use | Neighbours and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| Live identity | Rebuild a whole candidate from the script. Labels or order alone cannot select identical siblings. | Keep live edits and detached snapshots for Station and the 45 cats. | Python writer, P01 and P04. The host owns received edits. | Keep `Scene`, `freeze`, `Drawing` and `ncf`. “Save” would suggest a write. | Retain a child, freeze twice, change only its contribution. | Keep handle classes private. Revisit a public type for an actual typing task that inference cannot express. |
| Property and track | Always retain the property and the contribution separately. A single object permits crossing clocks. | Restrict the returned track to value replacement. Keep the sole ordinary shortcut. | Writer, P02. Apply the same selection rules to the TS comparison. | `set_key` means replacement. The author first looked for `keyframe` to add keys. | Add with the property or action, then revise through the returned track. | Keep explicit overlap. Revisit a wider track only if a necessary edit cannot be expressed on either creator. |
| Action and play | Expand each repeat into separate scene keys and repeat every correction. | Keep separate definitions and plays. Require an explicit selector for action edits. | Writer and NCF performance rules, P02. | `action`, `play` and `retime` distinguish definition, occurrence and revision. | Edit both peaks, move only the return. A failed retime preserves the first play too. | Keep per-copy direction separate. Reopen if changing a single play on one linked copy becomes the actual job. |
| Borrowed clock | Carry the creating rate or refuse unknown targets. Inline placement solves a relative offset at the cost of a window. | Trial one group read. Withhold wider support. | The live writer knows P01's rate. A library owns its scheduling math. | `group.fps` was predicted. `can_animate` cannot answer ordering. | Check before insertion. Retry with an exact later address. | Keep `controls` for snapshots. Withdraw if another supported group-only route preserves both drafts and the direct structure at every rate. |
| Units and validation | Hand-convert to fractions and manually locate saved keys. A rounded frame can move the cue. | Keep exact addresses, easing, value checks and local repair hints. | Python encoding under P02, reader checks under P08. | `seconds` tags the unit. Retain `at=` and the integer-only `frame=`. | Correct the original unit. Retry on the same track with both neighbours intact. | Keep list and tuple runtime acceptance. Revise hints after the full caller comparison. Reopen unit selection if a valid saved key becomes unreachable. |
| Recovery and authority | Stage a fresh build or discard and rerun the script. | Require per-operation safety and active ownership at mutation. Keep pending builders. | Writer through freeze, native reader through sample, host through acceptance. | Keep ordinary errors with the target, bad input and next action. No `commit` or `undo` on a draft. | Correct the input, complete the draft or select a current handle according to the stage. | Reopen compound edits if independent jobs must preserve unrelated live work through a failure that preflight and a fresh candidate cannot handle. |

Only the indicator author provided new unaided naming evidence. Other
spellings retain the installed vocabulary. No creative approval or
authoring speed measurement was collected.

## M13 migration and checks

1. **Keep correct calls unchanged.** Use `bounce.set_key(...)` for the
   local retake. Replace `bounce.hold(...)` with `lamp.x.hold(...)`
   to preserve today's saved scene motion, or `hop.hold(lamp.x, ...)`
   to request the other clock deliberately. Pass `lamp.x` instead of
   `bounce` as a new action target. Keep the result of `hop.linear`
   before replacing a local key. No file rewrite or top-level import
   change is required.
2. **Check both static and running callers.** Strict mypy accepted the
   two misuses on dev21. A scratch edit-only type rejected both while
   preserving `set_key`. A direct assignment scan under `../sdk/python/`
   found no use of a locally named returned track to create a sibling
   or bind a second action. The scan misses aliases, dynamic callers
   and outside scripts. A caller relying on the sole action shortcut
   must retain its track. Preserve the [checkout examples](../../../sdk/python/examples/README.md)
   and native editing via `from nothing.editor import Project` from dev22.
3. **Add negative producer cases with the redesign.** Repeat the two
   accidental clock crossings, track-as-target, foreign and inline
   ownership, and stale mask edits. Check the prior freeze, live state,
   correction and a subsequent edit. Compare both writers on shared
   behavior. Do not require today's surprising successes to keep passing.
4. **Test the rate in isolation.** Report `None` for static groups and
   the exact reduced fraction for timed ones. Assignment must fail.
   Repeat the unfinished action, inline group, meter, recording lights
   and warp controls. Preserve typed callers, the starter and all saved
   files. Keep dev21 available as the pre-change comparison and reinstall
   it in a clean environment to reproduce any migration failure. Keep
   the [M8 handoff](artist-handoff.md) on dev20.

## Verification

From `runtime/`, use the [installed wheel commands](../../../sdk/python/harness/README.md)
and run `python -IB -m unittest discover -s ../sdk/python/tests`. On
0.9.9.dev21, 247 package tests and 28 portable harness cases passed on
each CPython 3.11–3.15. The combined harness on 3.13 passed 53 Python
cases including the portable set and two Rust tests, using the Nothing
renderer on Apple silicon and the standalone NCF previewer.

The existing private TypeScript spike and dev21 replayed the
[18 paired cases and the precision regression](authoring-review.md)
with Node 24, CPython 3.13, Pillow 13 and the local Nothing renderer. The
paired film comparison checked 41 files per writer and all 45 edits
of each kind. The right eye was open at 12, closed at 13 and open
again on the return seek. The [surface scan](../../../sdk/python/experiments/inspect_surface.py)
matched M11.

## M13A results

**18 December 2026 · Private build 0.9.9.dev24 and npm 0.9.9-dev.24.**
Keep the edit-only track. Keep the group rate as a narrow trial.
The [Python](../../../sdk/python/README.md#play-a-gesture-twice-experimental)
and [JavaScript](../../../sdk/js/README.md#play-a-gesture-twice)
examples retain the track and the second play separately.

| Revision | Result |
| --- | --- |
| Change both peaks from 120 to 72 | The bare property refuses the action edit. The track changes only the local key. Neither using the track as a target nor adding a sibling through it succeeds. |
| Move only the second hop | Its start moves from 48f to 54f. The corrected peak and the original capture survive. [Paired assertions](../../../sdk/parity/check.py) compare both writers and the intended document change. |
| Retry two masks | A bad source still allows a retry. Once another mask installs, the old source, mode property and retained mode track refuse edits. The [installed track](../../../sdk/python/harness/test_handles.py) remains editable. This case is Python-only. |
| Borrow an unfinished group | The [meter](../../../sdk/python/harness/test_composition.py) needs no caller-supplied rate. At 16 fps, 8f and 1/2s collide. The helper refuses before insertion and accepts 3/4s on retry. |

The recording indicator matched all nine original files, including
revisions at 24, 24000/1001, 12 and 10 fps and the untouched still.
All 74 strict Nothing frame requests passed, including backward seeks.
The inline refusal and retry worked at a nonzero source head. JavaScript
has only timed groups in this subset and reports an exact ratio. Python
returns a `Fraction` or `None`. Equal rates grant no access to another
owner. A warp can still forbid a child.

**Comparison.** The bare action edit, sibling creation on a track and
write through a stale mode track all succeeded in dev21 and dev22.
All three failed on dev24. The starter script was byte-identical.
To compare [dev21](api-review.md#comparison-and-rollback) and dev22,
use each private build with its matching callers in a separate environment.
Run the [handle checks](../../../sdk/python/harness/test_handles.py) on
the current wheel. Leave the dev20 artist kit alone. The original
Python editor import and root JS runtime export were deliberately retired in
dev22. The [package guide](../../../sdk/README.md) names both entry points.

**Checks.** Each CPython 3.11–3.15 passed 252 package tests, 37 portable
cases and three cross-language cases on Node 24. The installed npm
tarball passed strict TypeScript usage checks and 20 JavaScript tests.
Strict mypy checked the [typed caller](../../../sdk/python/harness/test_route.py)
including two deliberate misuses. The [index](../../../sdk/python/harness/surface.md)
now covers 35 Python exports and 62 result types with public members.
On 3.13 the combined harness passed 74 Python cases, including the
portable set, and two Rust tests. Native and standalone checks ran
on Apple silicon. The 73 parity and 88 example checks also
passed. Counts overlap. The [18-case comparison](authoring-review.md)
and the separate precision regression passed. The installed dev24 packages reproduced the rendered
inputs byte for byte for each writer, including the Station and Lucky Cats
edits and all 45 restorations. Preserve the compact shared cases in Git.
Full production replays stay local.

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `3276de9b18e77f3cb9f8234d69c78f9215a0be520feae7bb8bd12df70d751c3d` |
| Python source archive | `629deff0c3dee88ef9bf46cea9aef6599e68cb67a907c6e9e0e20ae53c6d7d34` |
| Staged JS authoring package | `efe52668a78d54f738dfac189394890d8126177a889e2270e50b45b5f1a60c50` |
