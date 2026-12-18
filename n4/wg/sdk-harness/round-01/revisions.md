# Five changes worth trying

[First drafts](README.md) · [Review before revision](review.md) · [Jobs](../jobs.md)

The review exposed two recurring mistakes. A design took credit for work
someone else performed. Or it discarded information and then expected the
next author to recover it. These are separate second attempts. They share
the same briefs and keep the original five programming models distinct.
The revised API fragments are proposals.

## Values · Return the intended edit

**Before.** [J06](values.md#j06-return-a-proposed-change) matched a color
by counting equal byte strings. Even one match can be the wrong paint.
A value that describes the requested change can travel to a writer
without giving the Python program a file to commit.

```python
def tint(source):
    arrow = source.one("shape[along]")
    color = arrow.fill.paints[1].solid.color
    if color.value == "#F5B8FF80":
        return source.unchanged()
    if color.value != "#F9DE6680":
        raise ValueError(color.span)
    return source.substitute(color, "#F5B8FF80")

change = tint(n.parse(route_bytes))
print(change.diff())
```

Here parsing retains the bytes, a digest and the lexical interval for
each authored token. A missing or ambiguous selector fails. Substitution
returns a new value containing the old digest, old span and replacement.
The diff is reviewable offline. The writer receives the change and must
check the digest under its own write authority, validate the proposed
file in context and install it atomically. A stale no-op also needs a
revision check. On conflict show the intervening change and start again.

**What this buys.** The caller can prepare a safe proposal without a
running editor. J06 remains partial in a process with no cooperating
writer. A receiver with that authority can finish it. A full source
reader is a real extra dependency. Restricting it to received documents
keeps J01 unchanged.

**Hard check.** J15 can similarly represent a request for approval as
data. Two people can issue contradictory approvals from one old value.
The process that owns the active film must still arbitrate them. Returning
another value alone cannot perform that job.

## Objects · Preserve the identity of an authored choice

**Before.** [J10](objects.md#j10-add-and-move-a-view) identified points
with Python references. A recipient gets none of those references. A
closer approximation to an artist's intent is “that view of the ear”,
even after its coordinate changes.

```python
from fractions import Fraction

# study is an ordinary Python library maintained by the rigger.
head = study.recover(received, axes=("turn", "pitch"),
                     parts=("face", "ear", "fringe", "back"))
extra = head.insert("turn", key="extra", at=Fraction(1, 4))
extra.at(pitch=1)["ear"].points[5].move(-8, -8)
hand_off = head.drawing()

# A different process, after the fringe and note were edited.
again = study.recover(returned, axes=("turn", "pitch"),
                      parts=("face", "ear", "fringe", "back"))
again.column("extra").at = Fraction(1, 3)
proposal = again.changes()
```

**Open the helper.** Try the existing [motion study's convention](../sources.md#s09).
The author names the axis remaps, each row and column, and each part's
targets. Recover the actual references from the received drawing. A
coordinate is a value on the remap. A column key identifies its targets.
Validate the full part × row × column product, each vector length, ordered
stops, expected weight consumers and independent blink channel **before**
planning edits. Reject duplicate, missing, ambiguous or foreign consumers
of a helper being changed. Do not infer membership from similar timing.

Inserting adds an interpolated drawing per row and part. The later move
changes one remap stop. Keep the received targets and note byte for byte.
Repeat with paper, route and shadow, leaving the beacon alone. For each
subject compare the selected target at its old and new address. Comparing
the entire head can pick up unrelated body motion.

**What this buys.** J10 has a conditional path in a known convention.
Its two significant dependencies are the draft motion primitives and a
source reader exposing their connections and locations. Neither implies a
public grid class. An arbitrary collection of targets may lack this evidence.
Refuse reconstruction in that case. J03's anonymous dots require no durable
names. For J09, keep the explicit offset table. Identity by itself cannot
distinguish a shifted design from an editor's nudge.

## Performance · Record only the requested instant when possible

**Before.** [J03](performance.md#j03-request-the-cover-first) calculates
all 768 positions before the first cover. Most of those results are
discarded when the artist changes the formula. Can the recorder distinguish
a still computed independently from a story with a past?

```python
from math import sin, tau

def still(p, f):
    for i in range(16):
        y = 100 + 40*sin(tau*(i/16 + f/48))
        p.dot(20 + 40*i, y, radius=6)

cover = record(still, 36)
cover[0].png("cover.png")
loop = (record(still, f)[0] for f in range(48))
```

**No new recorder operation.** Use the original single-frame recorder,
pass the requested source index as ordinary input, and send the sequence
of stills to an encoder at 24 fps. The first cover now costs 16 authored
positions. A full loop pays 48 recording setups. The loop still discards
inter-frame relationships. A source producing continuous exposure or
motion blur needs a more precise time argument.

**Hard check.** The trick fails for J12 if a new recording begins settled
at the cut. Load the entire movement and replay to the requested instant.
Keep J04 as one ordered take so the recipient gets two independent
entrances. For J10, rendering more steps along the performance never
captures an unvisited corner. The drawings would have to travel separately.
Recording is useful even with that boundary left explicit.

## Session · Ask the host for a measurement with context

**Before.** [J12](session.md#j12-inspect-the-swing-inside-a-trimmed-shot)
asks for a group by name at frame zero of a film. That name can occur
twice in the same frame. A plausible number could come from the wrong use.

```python
view = h.open("cut/").snapshot()
use = view.row("V1", start=0)
angle = use.source.group("bob").rotation
first = view.at(0).read(angle, through=use)
print(first.value, first.unit, first.source_time, first.path)
answers = use.source.read(angle, frames=[4, 1, 24])
```

One snapshot pins the cut, use and source revisions. Map the parent instant
through the chosen occurrence, including its input curves. Return the
resolved time, path, units and value from the same evaluation as the
picture. A missing path or an unqualified name with two matches is an
error. Standalone source reads in this example use the same input history.
If a placement overrides the controls, its result may legitimately differ.

For a cold query of this bob the evaluator must visit the ten 1/240 s
steps per frame from the original rest state. It can answer sorted samples
in one replay and reorder the returned values. A changed earlier support
motion invalidates the corresponding history. Keeping the old snapshot
must either preserve the old answer or report expiration.

**What this buys.** J12 is conditional on a native ability to read the
evaluated rotation. This exposes the difference between a missing evaluator
and a clumsy Python query. J01 needs no explicit snapshot. J13 remains
an index walk with no media. J11 can now inspect both contacts in the
same evaluation, but numerical access still cannot identify a previous
repair. Preserve that gap.

## Requests · Start the request before the expensive work

**Before.** [J15](requests.md#j15-production-is-a-consumer-of-the-same-protocol)
requested an already rendered directory. The job actually begins when the
artist changes a texture. A request should distinguish the inputs to
generation from the validated output the film already has.

```python
@n.pictures(size=(160, 96), fps=30, frames=10)
def walls(q):
    # An artist-owned adapter invokes Blender on this private copy.
    render(q.inputs["scene"], destination=q.scratch, start=1001, end=1010)
    files = {i: q.scratch / f"{i}.png" for i in range(1001, 1011)}
    lost = [i for i, path in files.items() if not path.is_file()]
    if lost:
        return q.problem("Missing pictures", numbers=lost)
    return q.sequence(files, first=1001, origin=0, fps=30)

b = film.request("walls", walls, scene=dotted_snapshot)
c = film.request("walls", walls, scene=checked_snapshot)
film.accept(c.result())
late = b.result()
```

**What the names cost.** Before launch, the operator snapshots the
self-contained scene, texture bytes, producer code, tool version, settings
and seed. The adapter uses the pinned executable, opens that copy, renders
the ten numbered pictures into the job directory, logs the attempt and
reports exit or cancellation. It cannot write the live film. If a required
input is untracked, permit an explicit take and decline automatic reuse.

| Step | Producer evidence | Film evidence |
| --- | --- | --- |
| Approve A and export EAST | One generation with stripes | Keep the original cut, label, title, movie bytes, assets and output settings together |
| Amend to WEST | No new Blender starts | Only [54, 60) receives the revised label |
| Launch B, then C | Distinct pinned textures at the same path | Two request numbers for the same slot |
| C completes first | Validate all ten inputs, encode, verify profile, timing and coverage | Under a single owner check the slot revision, current request and both placements before switching to C |
| B completes last | Its work can remain available for inspection | An attempt to accept it fails the current-request check |
| Repeat A and cancel D | Reuse A's movie. A cancelled D has no complete result | Export A independently. C stays current. Report D unavailable if explicitly requested |

**Hard check.** A cache keyed only by file path could equate B with C.
A cache keyed on the entire film could rerender A for the label alone.
A matching content digest does not confer authority to publish. The
host must invalidate an outstanding acceptance if the required coverage
changes while work runs. Recheck eligibility and switch under one owner.
The small J03 request still needs only a local time and the formula.
No file editor or render farm is required to ask it for a cover.

## Three corrections shared across attempts

**J08 · Read the rows once.** Convert an incoming one-shot iterator into
a reusable table before the duplicate check. The Requests fragment
delivered zero IDs from a two-row iterator. Adding `rows = tuple(rows)`
at the start delivered both namesakes in an isolated test with a stand-in
for the rendering call. This trades memory for a complete preflight.
For a large input, spool validated rows to temporary storage.

**J11 · Replacing and adding differ.** With a known independent correction
owner, compute the contact difference with that correction disabled.
For a stationary follower, the result at full lean is (−1.5, −2). Set the
absolute correction to that answer. Repeating the calculation makes no
change. Adding it twice moves the contact to (−3, −4) relative to rest.
If the received file cannot distinguish this value from an artist's offset,
leave it alone and identify the missing owner. This is still partial.

**J14 · Validate the staged result.** For the specific RGB plates already
prepared with Rec.709 transfer and primaries, replace the Objects example's
filter and add the encoder settings below. Retain the command's other color
arguments. Tagging cannot convert an arbitrary input into this profile.

```python
filters = ("scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,"
           "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709")
encoder_options = ["-x264-params", "colorprim=bt709:transfer=bt709:colormatrix=bt709"]
```

With the same ten synthetic inputs, the local movie now reports limited
range, Rec.709 matrix, primaries and transfer. The native reader accepted
the two-row staged film. Validate the staged project **before** the rename.
For all five routes, compare identifiable source content against the
[independent order](../jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
as well as the mixed seeks. Profile admission alone proves neither timing
nor color fidelity.

## What is still open

Could an independent rigger implement the J10 repair using only supported
source access? Can a runtime expose a J12 measurement through a placement
without exporting its private scene structure? How much work belongs in
the host if the smallest outside producer returns one picture? Each has a
concrete counterexample above. No combination or binding strategy has yet
earned ratification.
