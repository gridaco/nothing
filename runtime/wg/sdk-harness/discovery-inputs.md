# What can a caller learn at the call site?

**M12C · 18 December 2026 · Internal API decision against private dev21**
· [Milestones](milestones.md) · [Six decisions](#six-decisions)
· [Consumer test](../../../sdk/python/harness/test_route.py)

**Keep ordinary Python inputs. Put the accepted form and the repair
on the method.** The guide helped an author finish a route and two
detours. A second reader using just Python help and annotations predicted
three wrong calls. Both read the same installed wheel.

| Decision | Scope for M13 |
| --- | --- |
| Keep | Distribution `libnothing`, `import nothing as n`, four root exports, optional modules, runnable starter, offline job index and typed handles. Use overloads for genuinely different call shapes. |
| Keep with a known limitation | Use `Sequence` for the read-only element type of ordered batches where narrowing would break callers. For authoring points, keys, easing and stops require a list or tuple at runtime. A checker can still accept a wrapper that the writer refuses. |
| Redesign | State the container and row shapes in local help. Name the affected item in errors. Reject an input that is also an iterator before reading it on a batch-only API. Validate counts and encode from the same captured values. |
| Defer | New public container types, a tool registry, generated signatures, checker plugins, accepting arbitrary streams in the writer and blanket widening across the package. |

**[M13C results](#m13c-results) · Private dev27.** Both writers now
reject partly consumed batches. The [installed guide](../../../sdk/python/README.md#revise-a-route)
and method help explain the input forms and how to retry. The study below
records the dev21 baseline. No new import, file rule or release follows.

## Return by another route

**First brief.** At 24 fps draw three stops on a mint line. An orange
traveler must reach them at frames 0, 6 and 12. Keep each axis editable.
Before discovery an independent coding agent expected `import libnothing`,
a project timeline, a stroke keyword on the polyline, `keyframe` and
`snapshot.save`. The import failed. The distribution summary supplied
`import nothing as n`. Module help pointed to the installed guide.
The first drawing succeeded on the first run after discovery.

The [tool index](../../../sdk/python/README.md#pick-a-tool) lists
`polyline` under a moving tip. The author found it through module help
and [Follow a contour](../../../sdk/python/README.md#follow-a-contour-experimental).
They chose two tracks because the brief needs independent edits.
`along` would have supplied one progress track. The guide explained why
`fill="freeze"` matters at frame 12. The default would restore the
starting position on that frame.

**Withheld revision.** Reverse the trip. The stops and horizontal keys
arrive as `UserList` objects. The vertical keys arrive once. Save this
return, move the bend to y = 18 and then move it to 24. Keep the earlier
drawings and the horizontal track. These are working dev21 calls.

```python
from collections import UserList
import nothing as n

stops = UserList([(140, 60), (80, 30), (20, 60)])
horizontal = UserList([(0, 140), (6, 80), (12, 20)])
vertical = iter([(0, 60), (6, 30), (12, 60)])

page = n.Scene(160, 90, fps=24, background="#10233CFF")
points = list(stops)
route = page.polyline(points)
route.stroke("#7BD8D1FF", width=3, join="round", cap="round")
dot = page.circle(at=points[0], r=5, fill="#FF8747FF")
x = dot.x.linear(list(horizontal), fill="freeze")
heights = list(vertical)
y = dot.y.linear(heights, fill="freeze")
before = page.freeze()

def detour(height):
    points[1] = (80, height)
    route.set_points(points)
    y.set_key(frame=6, value=height)
    return page.freeze()

first = detour(18)
second = detour(24)
```

The author tested the unconverted inputs first. No Y pair was pulled
on refusal. Conversion pulled all three. A last X key at frame 5 after
6, a nonnumeric last Y coordinate and a missing key at 7 each left the
working freeze byte-identical. Correcting the data worked on the same
handles. Each call is independent. If `set_points` succeeds, a later
failed `set_key` leaves the changed vertices in place.

The [maintained edit](../../../sdk/python/harness/test_route.py) reproduced
all three westbound drawings byte for byte. The [picture comparison](../../../sdk/python/harness/pictures.py)
sets the expected position independently at every frame, then seeks
back. The outbound and three return drawings matched all 72 strict
Nothing samples. The harness keeps the three returns.

## Where the guidance helped

A second coding agent used only public signatures, resolved hints,
overloads and operation docstrings. Both readers recorded predictions
before testing. They had different information. This comparison does
not measure how much one line of documentation helps.

| Call | Guide reader predicted for `UserList` | Method reader predicted | Dev21 accepts `UserList` | Ordinary generator | List |
| --- | --- | --- | --- | --- | --- |
| `page.polyline(points)` | Refuse | Accept | No | Refuse unread | Yes |
| `route.set_points(points)` | Refuse | Accept | No | Refuse unread | Yes |
| `dot.x.linear(keys)` | Refuse | Accept | No | Refuse unread | Yes |
| `source.request(frames=…)` | Unasked | Accept | Yes | Refuse unread | Yes |

The [offline guide](../../../sdk/python/README.md#keep-a-working-drawing-and-hand-off-a-revision)
already names the exception. On a live handle `inspect.signature` shows
`_Points` or `_Keys[_T]`. Resolving them with `get_type_hints` gives
`Sequence`, the same outer shape used by `Source.request`. The short
help says what the method does and leaves the representation unstated.
A cold caller can find the package and the full guide without a checkout.

```python
from importlib.metadata import metadata
from inspect import signature
from typing import get_overloads, get_type_hints

info = metadata("libnothing")
print(info["Summary"])
print(info["Description"].split("## Pick a tool")[1].split("## ")[0])
print(signature(route.set_points))
print(get_type_hints(route.set_points)["points"])
for variant in get_overloads(y.set_key):
    print(signature(variant))
```

Use that last example to inspect the current wheel. The Markdown
heading and private alias spellings are unsuitable for programmatic
dispatch. Keep `python -m nothing` a printable, runnable starter with
no writes on discovery. Keep the [installed examples](../../../sdk/python/tests/test_discovery.py)
as working calls. Add `polyline` beside `line` and `polygon` in the
drawing row. Link the same example from the motion row.

### Proposed method help

| Method | Put this at the point of use |
| --- | --- |
| `polyline` | Pass a list or tuple of (x, y) pairs. Each pair is a list or tuple of two numbers. Use `stroke` to paint the open route. |
| `set_points` | Supply the same number of vertices. Use the same pair form as `polyline`. Existing attachments keep their vertex indices. |
| `linear` | Pass a list or tuple of at least two (frame or seconds, value) pairs in strictly increasing time order. Each pair is a list or tuple. Keep the returned track for `set_key`. At the last key the underlying value resumes unless you use `fill="freeze"`. |
| `animate` | Use the same keys as `linear`. Supply one easing or a list or tuple with one easing per interval. |
| `Source.request` | Pass a nonempty ordered sequence of integer frames. `range` and `UserList` work. Repeated frames are sampled in order after the whole request passes validation. |

For known finite inputs, materialize once and keep that value for retry.
The method reader caught a gap in the first proposed help. `list(rows)`
leaves generator rows intact. If the rows are themselves iterators use
`points = [(x, y) for x, y in rows]`. Destructuring also rejects triples.
The caller decides whether reading a stream is appropriate and owns
recovery if conversion itself fails.

### When overloads earn their place

The [surface survey](../../../sdk/python/experiments/inspect_surface.py)
resolves implementation and overload signatures, including exported
constructors. On CPython 3.11–3.15 the wheel exposed 32 declared names,
59 reachable annotated types, 195 distinct member names and 130 distinct
callables by this traversal. Three have overloads. In a separate scan
41 callables had `Sequence` somewhere in an input, including nested
paint stacks. Some of those arguments already accept the full documented range.

| Receiver | What a single implementation signature misses | Decision |
| --- | --- | --- |
| `track.set_key` | Binding just `value`, or both `at` and `frame`, succeeds under `signature.bind`. Both calls fail at runtime. | Keep two overloads and the unit hint. The reader predicted the refusal. `frame=6` and `at=6` both revised the frame key. A seconds key needs its own unit. |
| `use.delay` | Both units look optional. Supplying both or neither binds but fails. | Keep exclusive `frames=` and `seconds=` forms. Preserve the previous direction on refusal. |
| `page.sequence` | Omitting the reference yields a handle with `content`. Passing a path gives a reference without it. | Keep the two return types. An empty inline sequence can be started but needs drawable content to freeze. |

Retain [M12A's narrower returned track](authoring-handles.md#receiver-contract)
in both hints and runtime. Expose its supported edits through completion.
An annotation cannot establish owner, action eligibility or an active
placement. Keep the [M12B migration](placement-time.md#m13-migration-and-checks)
in help and errors when the writer changes.

## Which hint survives a second caller?

We tested the installed package and four scratch signature models with
strict mypy 1.18.2 on CPython 3.13.11. The models change only static
admission. Execute the expressions separately against a fresh dev21
scene to distinguish a valid call from a convenient annotation.

| Model | First 38 working calls kept | 9 more working calls kept | `UserList` calls allowed out of 6 |
| --- | ---: | ---: | ---: |
| Installed `Sequence` | 38 | 9 | 6 |
| Direct list or tuple union | 14 | 0 | 0 |
| Bounded item variables and specialized overloads | 33 | 3 | 0 |
| Additional overloads for literals, clocks and nested points | 38 | 3 | 0 |
| Structural protocol using iteration and `copy` | 32 | 8 | 0 |

These selected 47 calls passed both Python and the original checker.
Every model refused six ordinary iterators and 19 wrong-value probes.
The static sketches measure acceptance of each expression. Runtime
validation, native playback and discovery need their own checks.

**Why the simple change breaks good code.** The route author keeps
`list[tuple[int, int]]` for both coordinates and keys. A parameter of
type `list[tuple[int, float]]` would let a function write fractional
values into the caller's integer list. The checker refuses to pass it.
A read-only `Sequence` accepts that list. Inline literals can receive
context that a previously stored variable no longer has.

- A concrete bounded type variable helped the scalar case. Inline
  mixed frames and `seconds`, list rows and prebound path or discrete
  values exposed other failures. A module-level bound depending on
  the property's free value type was rejected.
- The most specialized model used 20 overload declarations for six
  operations. After the first 38 successes, valid narrower blend and
  path literals, mixed easing and heterogeneous points exposed six
  more losses. A structural `copy` requirement admitted a custom
  sequence the wheel still rejects. `Annotated` metadata alone left
  the checker accepting `UserList`.
- Six other runtime-valid forms already failed static checking,
  including integer list rows for scalar keys, inferred mixed clock
  lists and list-shaped gradient stops. Prefer tuples for fixed
  positions. For mixed times write the pairs directly at the call
  or supply suitable context. A wide list-row type can even accept
  the value and address in the wrong order.
- Dev21's hints accepted three ineligible action targets and five
  count, ordering, Boolean or easing mistakes. The writer refused
  them. Retain those checks even if a future checker catches more.

**Migration cost in this checkout.** A second comparison ran mypy
with `--check-untyped-defs --follow-imports=silent` on the examples,
first with dev21 hints and then with scratch substitutions for points,
keys, easing, stops and paint stacks. The direct union added 12
diagnostics on 11 previously clear lines across
[By Air](../../../sdk/python/examples/by_air.py), [Coast](../../../sdk/python/examples/coast.py),
[Delivery](../../../sdk/python/examples/delivery.py), [Orbit](../../../sdk/python/examples/orbit.py)
and the [native examples](../../../sdk/python/examples/test_native.py).
Both the key list and easing list failed on one line in By Air.
The example sweep had 123 existing diagnostics and rose to 135.
It is a differential check. The smaller [strict caller](../../../sdk/python/harness/test_route.py)
passes today.

### What if we accept more inputs?

We compared two outside adapters. Both refused ordinary iterators,
recognizable iterator hybrids, text, binary buffers, mappings and sets
before conversion. They copied a finite input once and rejected a count
change. The narrow version required a list or tuple. The other admitted
ordered `Sequence` inputs. Both reproduced all three return drawings
and recovered after a bad final vertex with list and tuple inputs. The
broader one did the same with `UserList` and `deque`. Both required
separate decisions about the rows.

The broader rule is feasible. It would turn a [tested refusal](../../../sdk/python/tests/test_animation.py)
into a write. It also requires consistent handling wherever a value
travels. Points reach tracks, morph targets, mesh and warp bases,
corrective curves and measurements. Keys reach actions and source
parameters. An outside author completed both revisions by choosing
when to copy. Keep that simple route and the current acceptance
boundary. Reopen widening if another author must pass an existing
ordered view directly and one explicit snapshot loses a real property
of the job. Require the previous draft, typed callers, nested values
and retry to survive before changing all affected producers.

## Three collection contracts

| Job | Accepted today | Limit to make visible |
| --- | --- | --- |
| Author a drawing or supply point data | Lists and tuples, including ordinary replayable subclasses. Use list or tuple rows of the required arity. | No implicit stream reads. Preserve order and take values at the call. Scalar ease and color strings remain scalars. |
| Request frames with `Source.request` or `render` | Ordered integer sequences, including `range`, `UserList`, `deque` and an integer array. | Reject text, binary views, unordered inputs and ordinary iterators. Validate the batch before sampling. Preserve duplicates. Rendering also checks the drawing and needs Nothing. |
| Build an exposure sheet or partition words | `Sheet` and `pages` deliberately accept ordered iterables. | An iterator can be consumed on error. A bad second duration left a third exposure unread. `pages` had already collected all words before reporting overlap at word two. Save the input first for retry. |

A producer probe checked 19 argument positions spanning geometry, point
keys, `vertex_progress`, direct and action tracks, easing, gradients,
layered fills, parameter keys, mesh, warp, triangles, drive, pose,
brush, skin and spring. Each refused an outer `UserList` and an ordinary
iterator. The iterator remained unread and the draft stayed unchanged.
The frame comparison intercepted render arguments for the wider cases.
The committed Metal comparison also actually rendered a `UserList`
request with repetitions.

Avoid inferring one item's rules from another's. An empty polyline
can exist. `vertex_progress` needs nonzero travel. A track needs two
keys. A placement parameter admits one. A referenced drawing can
require its own rate before mixed times can be ordered. A pose rejects
an outer wrapper while admitting one inside a part group. Preserve
that existing nested acceptance during cleanup. Keep the separate
contracts of [file mappings and extra entries](delivery-review.md#m13-migration-and-checks).
The [caption retry](library-helpers.md#save-the-break-list) further
distinguishes a stream of words from the reusable break instructions.

### When a list is also an iterator

A small counterexample explains why the current check needs repair
even if we retain the accepted containers. This is a dev21 failure
reproduction. Run it in a disposable scene.

```python
from nothing import Scene

class Cursor(list):
    def __init__(self, rows):
        super().__init__(rows)
        self.remaining = super().__iter__()

    def __iter__(self):
        return self

    def __next__(self):
        return next(self.remaining)

page = Scene(160, 90, fps=24)
points = [(20, 60), (80, 30), (140, 60)]
route = page.polyline(points)
route.stroke("red", width=3)
route.at_vertex(2).circle(at=(0, 0), r=4, fill="white")
pending = Cursor(points)
next(pending)
route.set_points(pending)   # dev21 accepts two remaining rows as three
damaged = page.freeze()
```

The original length is three, the encoded length two. The attachment
to vertex 2 is stranded. Nothing `check` succeeded. Strict rendering failed
at frame 0 and standalone preview diagnosed the missing vertex. Retrying
with the original three points failed because the live contour now has
two. In a separate scene, passing a partially read two-key cursor to
`x.linear` serialized one key. Both readers rejected the animation
and a retry hit an existing track. `Source.request` consumed a similar
cursor. Ordinary generators did not exhibit this failure.

**M13 producer rule.** At a batch boundary refuse a recognizable
`Iterator` before reading it, including a list subclass. Keep normal
list subclasses and named tuple pairs working. Apply the same principle
to nested batches and rows. Validate and encode the same captured
values. Refuse a mismatch between the reported length and captured
count. Never re-read caller data to check the count after encoding it.
Keep immutable values cheap to reuse. This protects the writer's edit.
Arbitrary code in caller-defined containers can still raise, mutate
its own state or consume other inputs. Make no rollback claim for that
code. Preserve the intentional iterable consumers.

## Six decisions

| Contract | Without it | Internal decision | Owner | Vocabulary | Revision and repair | Adjacent changes and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| Discovery | Search a checkout or guess an import, a timeline and a save call. | Keep the runnable starter and job index. Add local instructions for the common failure. | Distribution, module and method docs. | `libnothing` installs `nothing`. Keep `Scene`, `polyline`, `stroke`, `linear` and `freeze`. | Draw the trip, keep both tracks and change just Y. | Defer another catalog or alias. Revisit if an author with the installed index still cannot find the job. |
| Signatures | Rely on examples and discover overload choices by failure. | Keep resolved hints, distinct overloads and the broader read-only element hints. Disclose the container gap. | Python API and typed package. | Use `frame` or `at`, `frames` or `seconds`. Private aliases need no public imports. | Recheck prebound variables, mixed addresses, nested values and a wrong action owner. | Reopen narrowing if a maintainable signature keeps the working corpus and excludes wrappers without losing the error location. |
| Authoring batches | Convert at the call site. Reconstruct a stream if it was partly read. | Keep explicit conversion. Check one snapshot and refuse iterator hybrids. | Drawing writer under [P01](../ring-1.md#p01) and [P02](../ring-1.md#p02). | Say “list or tuple of pairs” and specify each slot. | Reject before a write. Name `points[2].y` for the bad last coordinate. Let the caller retry on the same handle. | Keep `set_points`, `vertex_progress` and mesh counts consistent. Revisit broadening with the ordered-view test above. |
| Frames and iterables | Materialize every batch or risk losing unvalidated input. | Keep checked requests and deliberate one-pass construction separate. | Source, render adapter, sheet and caption recipe. | `frames` preserves repeats. Say when the iterable is read. | Correct the last frame before any callback. Save the word stream for a second attempt. | Avoid a universal converter. Reconsider a streaming API only if a real producer cannot stage its required input. |

## M13 migration and checks

1. Preserve ordinary scripts, the [editor import](../../../sdk/python/README.md)
   and saved bytes. Keep the installed summary, starter and full guide
   consistent with the actual wheel. Repeat both independent discovery
   paths before claiming that the wording succeeds.
2. Add producer checks for the cursor before revising the validators.
   Require `TypeError` with the cursor untouched, unchanged draft,
   no callback or renderer launch, then a successful ordinary retry.
   Include a replayable subclass, inconsistent length, bad last row,
   unchanged attachment and an editable previous key. The affected
   path on dev21 needs reconstruction from the last good recipe.
3. Distinguish unsupported representation (`TypeError`) from bad count,
   order or interval (`ValueError`). Drive, pose, brush profile and
   spring inputs sometimes report a count failure for a wrapper.
   Separate these errors in M13 and flag the exception change for
   callers catching only `ValueError`. Use zero-based item indices,
   field, unit and remedy where known. Keep the precise time-pair
   diagnostics and avoid suggesting overlap to fix malformed input.
4. Recheck the [strict caller, installed harness and picture selections](../../../sdk/python/harness/README.md)
   after any signature change. Compare old and new diagnostics by call
   site. Restore the pinned dev21 environment to reproduce the baseline.
   Keep dev20 separate for [artist handoff](artist-handoff.md#artist-session).

On dev21 the [survey](../../../sdk/python/experiments/inspect_surface.py),
33 portable cases and 247 package tests passed on each CPython 3.11–3.15.
The combined 3.13 run passed 61 Python cases, including Nothing and standalone
NCF preview on Apple silicon, plus two Rust tests. Only the
representative caller, picture checks and signature survey stay in the
development harness. The alternative stubs, larger matrices, rendered
pictures and author workspaces stay local.

## M13C results

**18 December 2026 · Python `0.9.9.dev27` and JS `0.9.9-dev.27`.**
First reproduced the dev21 failures on dev25. A partly read list lost
the last attached stop, wrote a single animation key or issued an
incomplete sample request. A JavaScript array with its own `next` also
wrote one key. In both writers a retry could hit a track the author
never meant to install.

### Which inputs should I save?

| Operation | How to supply a reusable value | Recovery |
| --- | --- | --- |
| Draw, measure, animate or bind | Lists or tuples for batches and fixed rows. Copy a finite wrapper with `list(rows)`. For iterator pairs use `[(x, y) for x, y in rows]`. JS takes arrays and array pairs. | Keep a complete copy for retry. A bad value names its zero-based slot, for example `points[2].y`. An invalid last key reports the two addresses before any suggestion to overlap. |
| Request samples or render | Ordered frame sequences including `range`, `UserList`, `deque` and integer arrays. | Validate indices before the first callback or process launch. Repeated indices and backward seeks stay in order. Nothing still checks playback. |
| Exposures and words | Keep the ordered streams accepted by `Sheet` and `pages`. Each exposure row must itself be a pair. | Save a stream first if you will retry. Reading words can exhaust it before a later failure. Use reusable sequences for [extra entries](delivery-review.md#m13e-results) and [caption breaks](library-helpers.md#m13f-results). |

The private [Python](../../../sdk/python/src/nothing/_batches.py) and
[JS](../../../sdk/js/src/batches.ts) checks capture each batch once.
They reject recognizable iterators before reading entries and stop at
the first excess item. Counts and encoding use the captured values.
The 19 authoring inputs above refused wrappers, generators, partial
cursors and inconsistent counts. The [rig checks](../../../sdk/python/tests/test_rig_inputs.py)
retain the existing inner pose group sequence and named tuple rows.
An edit protects its own draft. No promise covers side effects in
caller code or rollback of an earlier successful call.

**Exception migration.** A caller catching only `ValueError` should
also handle `TypeError` for unsupported representations. Examples include
a wrapper passed for a drive curve, pose, brush profile or spring, an
invalid ease type and a Boolean or float passed as a frame to `beat`,
`wait`, `plan.at` or `during`. Wrong pair shapes also use `TypeError`.
Invalid batch counts, ranges and ordering still use `ValueError`.
JS now uses `TypeError` for noninteger frame inputs and `RangeError`
for integer bounds, too few keys and invalid order. Keep each failing
input separate from the corrected retry in the [producer tests](../../../sdk/python/tests/test_batches.py)
and [paired two-hop edit](../../../sdk/parity/README.md).

### Could the next caller predict the result?

Two independent coding agents recorded predictions before trying calls
on the installed dev26 wheel. One used the package guide. Another used
only method help, signatures, resolved hints and overloads.

- The guide reader guessed `import libnothing`. The distribution summary
  supplied `import nothing as n`. The new drawing index led to the exact
  outbound example, so this checks discovery. The withheld return and
  two detours checked adaptation. Both wrappers and the generator were
  refused as predicted. No Y key was consumed. The earlier drafts and
  horizontal track survived a duplicate time and a bad last coordinate.
- The method reader predicted all 12 combinations of four calls and
  three containers, all 18 key edits and 10 conversion cases. The earlier
  reader had misjudged three wrapper calls. These are different readers.
  Their results do not isolate the effect of the wording.
- Both readers found “save the complete input” ambiguous for an already
  materialized wrapper. Dev27 suggests `list(rows)`, distinguishes a
  malformed row from a bad coordinate and explains `at=6` on frame keys.
  The scripts from both trials replayed successfully. The four files matched the earlier
  drawings byte for byte and all 72 strict Metal samples matched the
  independent positions. The saved starter project was also unchanged.

**Signature decision.** Keep the prebound callers and disclose the
`Sequence` gap on the methods. The 92 expressions kept the same static
and runtime outcomes as dev25. All 47 ordinary and follow-up calls worked
both ways. Six wrapper calls still pass static checking and fail at
runtime. Six valid forms still need better static context. The example
sweep still reports the same 121 diagnostics in seven files. It is a
comparison, separate from the strict checks. The [workflow](../../../.github/workflows/check-libnothing-parity.yml)
now runs strict mypy on the whole Python writer and separately on the
[installed caller](../../../sdk/python/harness/test_route.py). All 33
modules pass. The previous check found eight errors across five files.
The survey still finds 35 exports and 62 result types with public members.
On Python 3.13 all 148 callable signatures and their resolved annotations
matched dev25, including the seven overloaded callables.

**Verification and rollback.** Each CPython 3.11–3.15 passed 278
package tests, 39 portable checks and four paired cases on Node 24.
The installed npm archive passed strict TypeScript and 27 tests.
On 3.13 the combined harness passed 76 Python cases including the
portable checks and two Rust tests. All 73 parity and 88 example checks
passed. The original [18 cases](authoring-review.md) and the additional
precision regression passed on Apple silicon. Each writer
reproduced its 61 prior inputs. Keep production media and scratch
callers local. To reproduce the old errors, use [private dev25](placement-time.md#m13b-results)
with its matching callers. The [batch tests](../../../sdk/python/tests/test_batches.py)
check current diagnostics and recovery. Rebuild damaged drafts from the
last valid recipe. Keep dev21 for M12 and dev20 for the artist handoff.

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `5b9eafc92cb9bbdabd1998a720e7438c18a822ad727a90bf8d30c43b1bf57efe` |
| Python source archive | `e9faf7b8fafb3d85ab691217388975ceea57011777de2513ab6f5b181067340b` |
| Staged JS authoring package | `596f1357657b1b60dcba92ea065fe3ef578e08bd1b624b0f04c993c1c84bef01` |
