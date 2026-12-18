# Five edits for libnothing

**M2B · 15 December 2026 · internal comparison**

Start with the [five eight-second films](five-briefs.md). Their second
cuts are the controls, including the corrected walkthrough. Each pair
below uses the same art and installed wheel. Only `import nothing as n`
comes from the SDK. The other spellings name local Python experiments.
Names and package boundaries remain open.

| Edit | Strongest alternative | Recommendation |
| --- | --- | --- |
| Fit longer copy | Fixed breaks and an explicit preview | Investigate optional access to existing N4 layout |
| Swap visible groups | Hold keys on a fresh group | Try a shared visibility recipe with new authors |
| Move the click | Add a signed offset to each pose | Keep relative timing local and separate it from easing |
| Repaginate a translation pair | Slice a fixed list | Try breaks by stable word ID across productions |
| Follow a moved button | Reuse a pair of coordinates | Keep layout local and test the saved relationship separately |

## Text measurement

**Change the coffee order.** Keep the bubble and type size. Ask for two
very large coffees. The designer allows 476 px for text inside a 590 px
bubble. This is a margin choice for this shot.

```python
# Before, keep the previous break after three words.
coffee.draw(("Actually, I need", "two very large coffees."))

# After, ask N4 about the candidate lines in one batch.
from fit import samples, fit_reply, rule_start
from host_bounds import host_bounds

reply = "Actually, I need two very large coffees."
role = "Cartoonist and editorial illustrator"
bounds = host_bounds(samples(reply, role), executable=editor)
coffee.draw(fit_reply(reply, bounds))
interview.draw(role=role, rule=rule_start(role, bounds))
```

The old second line measured 506.76 px. Both the editor and a rendered
ink check chose “Actually, I need two” / “very large coffees.” An explicit
preferred break wins if it fits. The recipe rejects copy it cannot fit
in two lines. For one known order, setting the break by hand is easier.

**Change the credit.** The rule used to start at x = 580. With the new
role, it would cross the lettering. Leaving a gap of 24 px after layout
places the rule at 745. Measuring visible ink puts it at 746. Either can
be a legitimate art direction. The caller must know which one it got.

| Arial 29, start anchor | Horizontal layout advance | Visible ink, x interval |
| --- | ---: | --- |
| `role` | 48.36 | [2, 48) |
| `role` followed by two spaces | 64.47 | [2, 48) |

The same two spaces moved centered ink 8 px to the left. A screenshot
cannot recover the reserved width. The existing headless editor's
[`layerGeometry`](../../spec/editor-session.md) supplies local layout bounds
for an isolated, unwrapped leaf without attached art or strokes. The
trial batched those leaves on a temporary timeline. The separate ink
probe sampled white Arial at integer origins using the wheel's strict
render adapter and Pillow. Both methods depend on the native reader.

**Decision.** Expose a narrow read only if the host setup proves a real
burden. An ideal optional query accepts literal line, font request and
anchor, and identifies its font environment. It should distinguish advance,
baseline-relative layout bounds, optional ink bounds and resolved faces.
This experiment only obtained the first two through the editor. Family
availability cannot establish the exact face or glyph fallback. Keep
break selection, padding, rounding and fit failure with the template.
See [NCF text](../../../ncf/spec/text.md) and [font handling](../../format/spec/project-format.md).

## Visibility intervals

**Swap the typing dots for the reply at frame 120.** The same pattern
selects the clock reading, subscriber number and English caption page.

```python
# Before, the helper's caller handles all time boundaries.
typing = scene.group(opacity=0)
typing.opacity.hold([(78, 1), (120, 0)], fill="freeze")
reply = scene.group(opacity=0)
reply.opacity.hold([(0, 0), (120, 1)], fill="freeze")

# After, draw into ordinary groups with a shared boundary.
from windows import during

typing = during(scene, start=78, end=120)
reply = during(scene, start=120)
```

Start is inclusive, end exclusive. A missing end keeps the last state.
The scene frame clock continues. The helper owns the new group's opacity.
Fade a child or a parent independently. The test switches colors at
frames 10 and 24 and compares a fading child to an uninterrupted sibling
throughout the interval. Invalid intervals fail before any group is added.
The recipe assumes a timed scene. Discard the draft if authoring fails.

**Removal test.** For one fixed interval, two keys already do the job.
Across four films the repeated work was handling frame zero, the last
value and an open end. An initial implementation wrapped the artwork in
extra groups. It raised the combined count from 129 to 207. Letting the
visibility group own its position brought that count back to 129 with
the same pictures. This is the strongest candidate for a shared recipe.
Entrance motion and fades remain separate tracks.

## Relative timing and easing

**Move Send later from four to five seconds.** The original delay
constant moved some keys. Hover and the camera still had absolute times.

```python
# Before, move the hover, approach and click together by hand.
tween(hover.opacity, [(78, 0), (85, 1)])
scale(button, [(CLICK - 1, 1), (CLICK, .953), (CLICK + 4, 1)])

# After, measure each gesture from the click.
from motion import Cue

cue = Cue(120)
cue.tween(hover.opacity, [(-18, 0), (-11, 1)])
cue.scale(button, [(-1, 1), (0, .953), (4, 1)])
```

The production accepts clicks on frames 66 through 151, leaving room for
approach and pullback. Moving the click by 24 frames shifted 343 keys
across 23 tracks. The first 24 frames hold the original first pose.
The remaining 168 match the original at the corresponding earlier time.
The checkmark still needs an explicit initial scale of zero.

**Removal test.** A loop adding the click frame to each offset yields
the same absolute keys. This one film supplies no reason to make a
scheduler global. Easing is an independent choice. The recipe samples
smoothstep every two frames and writes editable linear keys. On a
four-frame move from 0 to 100, frame 1 interpolates to 25 instead of
the exact 15.625. Retain the recipe for approximate motion. Test direct
curve authoring separately if matching a curve becomes a requirement.

## Text choreography and captions

**Insert “still” into “I draw before breakfast.”** English turns the
page before “before”. Korean stays in place through the change.

```python
# Before, the split moves when another word arrives.
first, second = words[:2], words[2:]

# After, w3 still identifies “before” after the correction.
from words import pages, cue

first, second = pages(words, break_before=("w3",))
cut = second[0].start
cue(line, "draw", start=24, end=40, active=SUN, idle=PAPER)
```

The insertion occupies frames 21–23. Index 2 then points to “draw”.
The ID break still lands on frame 44. At 40–43 the earlier English
page remains visible with no active word. Frames 44–191 match the
control. The unchanged translation is a test control. An actual
translation change would be a separate editorial decision.

**Reuse the color change for a title.** A span reserves its place
while invisible. In the late-night joke, the word “last” appears at
164 and stays visible.

```python
# Before
span = line.span("last", fill="#FFCB7000")
span.fill.hold([(0, "#FFCB7000"), (164, GOLD)], fill="freeze")

# After
cue(line, "last", start=164, active=GOLD, idle="#FFCB7000")
```

**Removal test.** For fixed words, slicing and two color keys are clear.
ID-based partitioning earns another trial when transcripts change. Keep
stable IDs and original separators with the producer. Require ordered,
nonoverlapping word intervals and reject unknown or duplicate breaks.
[Station](../../../sdk/python/experiments/station/README.md#keep-a-page-visible-during-a-pause)
hides a page during a gap. The interview holds it. Neither policy
belongs inside partitioning. A single timed span does not justify a
full subtitle or title framework.

## Relative positioning

**Move the button 80 px left.** The original script already had the
information to keep the cursor registered through regeneration.

```python
# Before, the right edge drives both calculations.
RIGHT = 941
x, y = RIGHT - 49, FOOTER + 11
FOCUS = RIGHT - 167

# After, collect the same relationships in one local value.
from walkthrough import Action, draw

action = Action(right=941)
draw(click=96, action=action)
assert action.tip == (892, 587)
```

The two Python constructions emitted identical NCF. The second one
makes ownership clearer for this template. It cannot give the saved
cursor a dependency on the button. At frame 96, editing only the saved
button group left the tip over white. Regeneration put it over purple.

**Counterexample.** The episode's playhead uses `bar.circle(uv=(1, .5), …)`.
Changing only the saved width key from 754 to 545 moved the attached dot
from x = 1017 to 808. This relationship survived because it was authored
in NCF. Prefer [existing attachments](../../../ncf/spec/attached-drawables.md)
where they express the job. Test independent cursor and camera targets
across groups before proposing another format feature. This experiment
only disproves the claim that shared Python coordinates survive alone.

## Evidence and limits

This was a removal comparison against the five revised M2A productions
on Python 3.13 with the installed private wheel, Apple M4 Pro and Metal.
All 960 corresponding PNG frames matched byte for byte. A second set
of six eight-second cases exercised timing changes, source edits and
opacity. The host and raster checks used two Arial templates.
The private kit contains the runnable scripts, output, tests and
directions for repeating the measurements. These same-model author
trials establish feasibility. They do not establish that a new author
will discover the helpers or finish a full edit without assistance.

**Next test.** Start fresh authors with the distribution name and one new
brief. Compare a concise installed example against plain public operations.
Require a revision and an assembled timeline. Record wrong imports, helper
choices, rework and visible errors. A helper that is hard to find or
simply shifts manual edits to another file should stay local.
