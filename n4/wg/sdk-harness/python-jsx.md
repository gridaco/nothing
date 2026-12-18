# Would optional JSX help Python authors revise a scene?

**[Trial result on dev19](ergonomics.md) · Defer.** All three scripts
handled both the change of destination and the change of parent.
The trial tag loader lost source locations. The proposal below records
the question as it stood before the comparison.

**Idea for discussion · 17 December 2026.** The Python JSX handoff
proposes optional tags for nested artwork. No syntax, package, file
extension or milestone has been chosen. The [SDK discussion record](shared-sdk.md)
tracks the separate questions about shared implementations and document
inspection.

> Can someone see which objects travel together, then change one of
> them without disturbing its siblings, more easily than in ordinary
> Python?

## The small example

The handoff builds a group from a list of names. The existing SDK names
the parent explicitly. This version gives each label a position.

```python
def add_team(parent, names):
    team = parent.group(name="team")
    for row, name in enumerate(names):
        team.text(name, at=(20, 40 + 32 * row), font="Arial", size=24)
    return team
```

With the private dev18 wheel, an empty list left the group in place.
A single label and the sequence River, Sky, River preserved the input
order and duplicate. The returned handle still accepted an animation
after the first snapshot. This checks the ordinary Python example only.

The handoff also sketches a context manager and a tag expression.
Both are hypothetical. A tag version of the list might look like this
before insertion into a parent.

```jsx
<Group name="team">
    {[<Text at={(20, 40 + 32 * row)} font="Arial" size={24} value={name} />
      for row, name in enumerate(names)]}
</Group>
```

For a flat list the loop is easy to read. The tag version still owes
the author an answer about where the group is inserted and how to
obtain a handle to it. Equal pictures would not settle those questions.

## A harder edit

In [Station in Python](../../../sdk/python/experiments/station/station.py#L40),
the route carries the train. The train carries the ticket and the
number 07. The title stays outside the route's zoom.
[Station in Motion Canvas](../research/video-editor/direction/motion-station.tsx#L27)
shows those relationships with nested tags and keeps references to
animate selected objects. [Motion Canvas references](https://motioncanvas.io/docs/references/)
illustrate how JSX can create actual scene objects immediately.

**Change the last stop after the first version is approved.** At frame
96 move the train's local endpoint from 400 to 300. With the route's
zoom unchanged, its screen position moves from 1080 to 970. The ticket
and number should follow. Keep the title fixed and the first snapshot
unchanged. [The existing Python revision](../../../sdk/python/experiments/station/README.md#let-the-parent-carry-the-badge)
uses a retained track handle.

Compare three ways of expressing that edit.

| Form | What it tests |
| --- | --- |
| Explicit parents, loops and ordinary helpers | How well the current SDK supports the revision |
| Equally nested ordinary Python calls | Whether visible grouping alone explains the gain. The [early values sketch](round-01/values.md) illustrates this style. |
| Optional tags mixed with Python expressions | Whether tags make ownership or paint order easier to follow once nesting is held constant |

The [cat parade](../../../sdk/python/examples/lucky.py) is a counterexample
where seat arithmetic and independent delays dominate. A syntax that helps
one shot can remain optional. The useful evidence would be fewer wrong
edits, clearer recovery or easier discovery by another author using the
same tools.

## What the handoff leaves open

- **One drawing.** Today's calls insert into an existing parent and
  return handles. Constructing a detached tree can reverse when the
  parent and children come into existence. Can both styles preserve
  evaluation order, ownership, defaults, handle identity, errors and
  snapshots? The [first SDK trial](trial-01.md#decision-after-the-trial)
  found no advantage in a second public scene hierarchy.
- **One ordinary Python path.** The proposal keeps the complete SDK
  usable on stock CPython without a syntax package or a manual build.
  Tags need translation before ordinary Python parsing. An explicit
  entry command and an opt-in loader for a separate file type are
  possibilities. An import inside a file cannot enable parsing of that
  same file. [python-jsx](https://pypi.org/project/python-jsx/) documents
  an import-hook precedent. Its `.px` extension is only an example.
- **Usable diagnostics.** Compare empty, single and repeated names,
  sibling order and a child expression with a visible side effect.
  A mismatched closing tag should identify the original file and line.
  Also check formatting, navigation, completion, type checking and the
  experience of a collaborator using only ordinary Python.
- **An editable handoff.** A recipient opening the resulting NCF should
  need no syntax plugin. Tags alone cannot add a saved component or
  extend [placement inputs](../../../ncf/rfcs/placement-inputs/README.md).

If a helper or ordinary nesting gives the same revision experience,
keep the simpler form. An advantage that depends on a new scene
model belongs in a separate comparison. The [subsequent trial](ergonomics.md)
kept one drawing model and used a third-party loader in isolation.
