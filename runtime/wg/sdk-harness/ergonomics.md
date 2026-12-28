# Who carries ticket 07?

**17 December 2026 · Private authoring trial · libnothing 0.9.9.dev19**

**Keep explicit parents and ordinary functions as the default.** A ticket
drawn by `ticket(train)` travels with the train. Change the parent to the
map and both the rectangle and its number stay at the station. Nested
Python and optional tags made that relationship visible in the layout
of the source. Neither improved the observed revision outcome. Keep the
nested recipe local and defer SDK support for tags.

## One drawing, three scripts

The [original question](python-jsx.md) was whether a second author
could tell what moves together. We held the drawings, clocks, reusable
parts and the installed SDK fixed. Each authoring style could name a
part, repeat it and keep real handles for the next edit.

| Style | Where the parent comes from | How the author gets the train |
| --- | --- | --- |
| Imperative Python | A method receiver or function argument | `train = line.group(at=(-400, 0))` |
| Declarative Python | A list of children applied to a group | `Group(..., ref=trains.append, children=[...])` |
| Optional JSX in Python | The enclosing tag, using the same group helper | `<Group ... ref={trains.append}>` |

In the two nested scripts a part is an ordinary function of its future
parent. `line = map_art(page)` draws the parent first, then the children
in order. `train, = trains` checks that exactly one handle came back.
This callback is a cost of these particular recipes. Other ways of
keeping a reference are possible.

The JSX script used [python-jsx 0.4.0](https://pypi.org/project/python-jsx/0.4.0/)
in a separate CPython 3.13 environment. Its import hook read a `.px`
module. A local adapter passed properties and children to the same
functions as nested Python, expanding a list of children in place.
All three scripts wrote ordinary editable projects. The first two ran
with only the private wheel in a clean environment.

## Move the train

In [Station](../../../sdk/python/experiments/station/station.py#L40),
keep HARBOR, the caption break, the five stops and the zoom. Shorten
the run after approving the first take. All three scripts returned
the same kind of track and used exactly this edit.

```python
page, track = shared.station_take(style)
approved = page.freeze()
track.set_key(frame=96, value=300)
revised = page.freeze()
```

A mistaken request for frame 95 failed without changing the drawing.
The correct request changed just the existing key from 400 to 300.
At frame 96 the train and ticket moved from screen x 1080 to 970.
The approved take stayed intact. A fresh build with the new endpoint
matched the revision and setting 400 again restored the original bytes.

## Leave the ticket at the station

A second brief kept the shorter run. Leave both parts of 07 above the
second stop from the right. They must still inherit the map zoom. This
time the author changes the recipe and draws a fresh take.

**Imperative Python.** Name a different parent in the same call.

```diff
-    ticket(train)
+    ticket(line, x=STOPS[-2])
```

**Declarative Python.** Move the call into the outer list after the train.

```diff
             Circle(at=(0, 0), r=18, fill=AMBER),
-            Ticket(),
         ]),
+        Ticket(x=STOPS[-2]),
     ])
```

**Optional JSX.** Move the same part past the closing tag of the train.

```diff
                 <Circle at={(0, 0)} r={18} fill={AMBER} />
-                <Ticket />
             </Group>
+            <Ticket x={STOPS[-2]} />
         </Group>
```

Three fresh coding agents each saw one version, predicted the edit and
produced identical NCF on the first attempt. The ticket belongs to the
route at local x 200. Between frames 24 and 96 its center moves from
840 to 860 as the map zooms. The train travels from 240 to 970. A
ticket fixed to the screen would fail this check even if one frame looked
right. Only the ticket band changed in the sampled pictures.

One attempt per form leaves speed and preference open. This was a
source revision by coding agents. The [artist handoff](milestones.md#next-decisions)
still needs its own undisclosed edit.

## Sync the cats

In [Lucky Cats](../../../sdk/python/examples/lucky.py) fifteen seats each
use three time windows. Turn the middle ripple into a single wave
without changing the solo, finale, blinks or twitches. The imperative
loop, nested comprehension and tag comprehension all needed the same
timing rule.

```python
wave = 2 * seat if start == 40 and not together else 0
```

`shared.shop(style, together=True)` matched clearing the wave delay on
the fifteen existing middle placements. Seat zero was already on time.
Only fourteen delays in `main.nothing` changed. The sources, markers and
thumbnail stayed identical. The useful abstraction here was the middle
cue. Syntax did nothing to simplify the three windows required to
[isolate one play](film-toolkit.md#one-blink).

## What the author pays for

| Nonblank source lines | Imperative | Nested | Tags |
| --- | ---: | ---: | ---: |
| Group of names | 5 | 6 | 8 |
| Station route | 10 | 14 | 16 |
| Cat placements | 9 | 9 | 9 |
| Whole authoring module including imports | 25 | 31 | 35 |
| Extra local helpers beyond the shared art | 0 | 23 | 29 |

Counts include definitions and closing delimiters, excluding comments
and docstrings. All three use 47 common lines plus the original film
recipes. The tag adapter accounts for six of the 29 helper lines.
These counts describe the tested spelling. They do not measure reading
time or the cost of maintaining a parser.

The [group of names](python-jsx.md#the-small-example) kept an empty group,
a single label and the order River, Sky, River. The group remained
animatable after freezing. Failures exposed differences hidden by
identical output.

| Probe | Direct calls | Nested calls | Tags |
| --- | --- | --- | --- |
| Invalid parent position, generator of names | Rejected before iteration | Read the generator first | Read the generator first |
| Bad second label | Trace pointed to the text call | Trace pointed to applying the group and drawing helpers | Trace pointed to `<string>` and the same helpers |
| Retrieve the route with `inspect.getsource` | Found | Found | Raised `OSError` |

No style inserted an invalid parent. Both eager lists evaluated their
expressions before insertion. With a valid parent and a bad second
label, **all three** left the first label in place. Retrying on a clean
scene succeeded. Nesting alone gives no rollback guarantee.

A mismatched closing tag named both tags but supplied no original
filename or line. In a separate typed probe, mypy 1.18.2 caught a
string passed as an integer coordinate to both Python functions. It
rejected raw tags. With the package's codec and mypy plugin it parsed
the example but missed the mistake through our untyped properties
dictionary. Ruff 0.14.10 could format both Python calls and failed to
parse both tag spellings. These results apply to the tested adapter
and tools. IDE completion and navigation remain unmeasured.

## Six decisions

| [Question](design.md#six-decisions-for-every-proposal) | Recommendation |
| --- | --- |
| What works today? | Give the ticket one function, pass its parent and return the track the next edit will need. |
| Ship anything? | Keep teaching direct calls. A local nested recipe is enough for now. Defer syntax support until repeated revisions favor tags over both alternatives and preserve useful diagnostics. |
| Who owns it? | Grouping and references fit author-side recipes over existing handles. No new primitive, saved component, evaluator or editor access was required. |
| What to call it? | Use production names like `ticket` and `wave`. `Group`, `ref` and `.px` are trial choices. We did not test name discovery. |
| How should it feel? | Make the parent, paint order, moment of insertion and returned handle predictable. Preserve original error locations and show what remains after failure. |
| What else changes? | Leave the current scene and snapshot contract intact. A future syntax trial must demonstrate a better edit and account for eager expressions and recovery. |

Across five projects the complete set of 28 files matched byte for byte
per style. Four projects had independent controls from the existing
recipes. The new ticket revision had three independent edits plus
ownership and screen position checks. We sampled each distinct project
once per test sequence in Nothing on Metal with Arial, including repeated
seeks, for 315 frame requests. Equal files allow sharing render evidence.
They cannot establish that two interfaces are equally easy to use.
