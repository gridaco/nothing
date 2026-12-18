# Direct the same shot in Python and TypeScript

**17 December 2026 · Design comparison** · [Where the code belongs](authoring-core.md) · [What would count as parity](behavioral-parity.md)

**Keep the same creative decisions in both languages.** A parent owns
the drawing. A handle identifies the thing to revise. A snapshot keeps
the approved take. Python uses named arguments and TypeScript offers
options objects. Both designs below work with either a language-native
builder or a shared Rust builder.

Python follows the private [dev19 authoring surface](../../../sdk/python/README.md).
The JS examples use the private trial's calls. The
[existing TypeScript kit](../../web/editor-kit/README.md)
controls an editor session. It supplies none of these builders. Names,
imports and packaging remain open. The [private spike](paired-spike.md)
exercised the bird and slide on Node. [Station and Lucky Cats](paired-films.md)
then exercised track and placement ownership on the same runtime.

## Let the second bird answer

An artist sends [one drawing](../../../ncf/docs/media/bird-pair/bird-hop.nothing).
Use it twice. Make the right bird hop a quarter second late. After
approval, the director asks for a blink on frame 8 as well.

**Python**

```python
import nothing as n
from nothing.edit import controls

art = "bird-hop.nothing"
bird = controls(art)
eye = bird.parameters["blink"]

pair = n.Scene(416, 216, fps=24)
pair.sequence(art, start=0, duration=48)
right = pair.sequence(art, start=0, duration=48, at=(208, 0))
right.delay("hop", frames=6)
approved = pair.freeze()

right.parameter(eye.name, [(0, eye.base), (8, eye.max), (12, eye.base)])
revised = pair.freeze()
```

**JavaScript with TypeScript declarations**

```ts
const art = "bird-hop.nothing"
const bird = controls(artBytes)
const eye = bird.parameters.get("blink")
if (!eye) throw new Error("This drawing needs a blink control")

const pair = new Scene(416, 216, { fps: 24 })
pair.sequence(art, { start: 0, duration: 48 })
const right = pair.sequence(art, { start: 0, duration: 48, at: [208, 0] })
right.delay("hop", { frames: 6 })
const approved = pair.freeze()

right.parameter(eye.name, [[0, eye.base], [8, eye.max], [12, eye.base]])
const revised = pair.freeze()
```

Here the JS host supplies `artBytes` from its file or resource picker.
The existing Python lookup takes a path. Either can inspect a frozen
drawing in this design. The two calls to `sequence` keep a relative
link. Neither implicitly attaches the lookup to the placement.
Deliver `revised.ncf()` as `pair.nothing` beside the unchanged source.
The snapshot owns the parent bytes. A later change to the linked
artwork can still change the picture when the film reopens.

**Try the wrong edit between approval and the blink.** Give the second
key the same frame as the first. Each call below must fail before
writing a key. Correct it on the same handle using the final two lines
of the corresponding example.

| Direction | Python | TypeScript |
| --- | --- | --- |
| Mistake | `right.parameter("blink", [(0, 0), (0, 1)])` | `right.parameter("blink", [[0, 0], [0, 1]])` |
| Remove just the blink | `right.parameter("blink", None)` | `right.parameter("blink", null)` |
| Leave a constant open eye | `right.parameter("blink", 0)` | `right.parameter("blink", 0)` |
| Restore both original hops | `right.delay("hop", frames=0)` | `right.delay("hop", { frames: 0 })` |

A misspelled `wink` is a different failure. Looking it up first gives
a Python `KeyError` or a missing JS map entry. A known frozen `Shot`
can reject the assignment itself. A bare link can precede its file, so
a syntactically valid name survives writing and fails when the reader
checks the link. Clear exactly `"wink"`, then set `"blink"`. A correct
spelling alongside a bad one leaves the bad assignment in place.
[Control discovery and recovery](inspection.md#what-can-this-bird-do)

### Keep the hop and release the blink

The [B6 variant](authoring-review.md#one-name-two-controls) arrives
with a keyed eyelid and an action both named `hop`. Keep the second
bird six frames late. Hold its eye open for one take, then restore
the artist's blink. Both excerpts start with two fresh placements.

```python
right.delay("hop", frames=6)
right.parameter("hop", 0)
held = page.freeze()
right.parameter("hop", None)
released = page.freeze()
```

```ts
right.delay("hop", { frames: 6 })
right.parameter("hop", 0)
const held = page.freeze()
right.parameter("hop", null)
const released = page.freeze()
```

At frame 8 the eye closes only in the released take. Both takes peak
at frames 14 and 34. Zero frames of delay clears the delay. A zero
weight holds the eye open. An omitted parameter value is an error.

## Shorten the train journey

Keep [Station](ergonomics.md#move-the-train)'s title, map zoom, stops
and captions. These are excerpts from the route drawing. The film's
`line` group owns the zoom. Its `ticket` helper draws the background
and the number 07 together.

```python
train = line.group(at=(-400, 0))
train.circle(at=(0, 0), r=24, fill=NAVY)
train.circle(at=(0, 0), r=18, fill=AMBER)
ticket(train)
travel = train.x.linear([(24, -400), (96, 400)], fill="freeze")
approved = page.freeze()

travel.set_key(frame=96, value=300)
revised = page.freeze()
```

```ts
const train = line.group({ at: [-400, 0] })
train.circle({ at: [0, 0], r: 24, fill: NAVY })
train.circle({ at: [0, 0], r: 18, fill: AMBER })
ticket(train)
const travel = train.x.linear([[24, -400], [96, 400]], { fill: "freeze" })
const approved = page.freeze()

travel.setKey({ frame: 96, value: 300 })
const revised = page.freeze()
```

Frame 95 has no key. Four seconds is the right instant at 24 fps but
the wrong address for this edit. Both requests should fail. The latter
can point to the existing frame 96 key on this track.

**Now park 07 at the second stop from the right.** Rebuild the shorter
take with `ticket(line, x=STOPS[-2])` or
`ticket(line, stops.at(-2))` in place of `ticket(train)`.
The train keeps moving and the map carries the ticket. This is a
[change to the recipe](ergonomics.md#leave-the-ticket-at-the-station).
It requires neither reparenting a live object nor rewriting a saved file.

## Bring fifteen paws up together

In [Lucky Cats](../../../sdk/python/examples/lucky.py) each seat has three
placements. The opening and finale stay as approved. The crew wants the
middle wave in unison. Keep just those fifteen handles during setup.
Here `cast` supplies the same shots and seat numbers, and the local
`stage` helper positions each copy. The film runs at 24 fps.

```python
middle = []
for seat, shot in cast:
    for start, end in [(0, 40), (40, 96), (96, 168)]:
        cat = film.place(shot, start=start, source_start=start, duration=end-start)
        stage(cat, seat)
        cat.delay("blink", frames=(7 * seat) % 17)
        cat.delay("twitch", frames=(11 * seat) % 19)
        if start == 40:
            cat.delay("wave", frames=2 * seat)
            middle.append(cat)
approved = film.files()

for cat in middle:
    cat.delay("wave", frames=0)
revised = film.files()
```

```ts
const middle = []
for (const [seat, shot] of cast) {
  for (const [start, end] of [[0, 40], [40, 96], [96, 168]]) {
    const cat = film.place(shot, { start, sourceStart: start, duration: end - start })
    stage(cat, seat)
    cat.delay("blink", { frames: (7 * seat) % 17 })
    cat.delay("twitch", { frames: (11 * seat) % 19 })
    if (start === 40) {
      cat.delay("wave", { frames: 2 * seat })
      middle.push(cat)
    }
  }
}
const approved = film.files()

for (const cat of middle) cat.delay("wave", { frames: 0 })
const revised = film.files()
```

Seat zero was already on time. Expect fourteen changed assignments.
The seat math stays in the film. A loop is a sequence of independent
edits. A failure on seat eight cannot promise rollback of seats zero
through seven. The [one-play question](film-toolkit.md#one-blink)
remains open in both languages.

## Fit the second play exactly

A marker slides along a strip over twelve frames. Play it again at 1½ speed for two passes,
fading in over ten frames and out over a quarter second. Then make
only that second occurrence faster. The dot makes the translation in
the [Python retime case](../../../sdk/python/tests/test_animation.py#L203)
visible. The fades blend the position toward the underlying pose.

```python
from fractions import Fraction
from nothing.animation import seconds

page = n.Scene(120, 40, fps=24)
marker = page.group()
marker.circle(at=(10, 20), r=5, fill="#FF8054FF")
slide = page.action("slide", duration=12)
slide.linear(marker.x, [(0, 5), (12, 45)])
slide.play(start=0)
again = slide.play(start=seconds(1, 2), rate=Fraction(3, 2), repeat=2,
                   fade_in=10, fade_out=seconds(1, 4))
approved = page.freeze()

# The first request below should fail. Retry with the full change.
# again.retime(start=seconds(1), rate=2)
again.retime(start=seconds(1), rate=2, repeat=1,
             fade_in=6, fade_out=0, fill="freeze")
revised = page.freeze()
```

```ts
const page = new Scene(120, 40, { fps: 24 })
const marker = page.group()
marker.circle({ at: [10, 20], r: 5, fill: "#FF8054FF" })
const slide = page.action("slide", { duration: 12 })
slide.linear(marker.x, [[0, 5], [12, 45]])
slide.play({ start: 0 })
const again = slide.play({
  start: seconds(1, 2), rate: ratio(3, 2), repeat: 2,
  fadeIn: 10, fadeOut: seconds(1, 4),
})
const approved = page.freeze()

// The first request below should fail. Retry with the full change.
// again.retime({ start: seconds(1), rate: 2 })
again.retime({
  start: seconds(1), rate: 2, repeat: 1,
  fadeIn: 6, fadeOut: 0, fill: "freeze",
})
const revised = page.freeze()
```

The original fades occupy exactly sixteen frames. At twice speed,
two passes leave only twelve. Reject the entire first request,
including the otherwise valid new start. The repair deliberately
changes several fields together. Checking one field at a time could
reject a valid final state. [Expected samples and failure cases](behavioral-parity.md#the-second-play)

## What belongs in the language

| Decision | Python today | Proposed JavaScript and TypeScript |
| --- | --- | --- |
| Choose a key | `frame=96` or `at=seconds(4)` | Exactly one selector in an options object. Show that choice in the declarations and check it at runtime. |
| Look up a control | Read-only ordered mapping, separate action names | Read-only map view with `get` and ordered iteration, separate action names. Avoid object prototype keys. |
| Pass exact time | Integer frames, `Fraction` rates and `seconds` | Integer frames, integer or `ratio` rates and `seconds`. Accept safe integer pairs or `bigint` pairs for ratios and seconds. |
| Leave or clear | Omitted retime fields keep their values. `None` clears a parameter. | Omit an unchanged retime field. Only `null` clears a parameter. Missing or `undefined` parameter values fail. |
| Hand off a take | `Drawing.ncf()` returns bytes. `files()` returns a fresh file dictionary. | A drawing returns a caller-owned `Uint8Array`. A composition returns a fresh file map with independently owned bytes. |

The TypeScript declarations show the alternatives at the call site.
The trial uses `{ frame: number, at?: never, value: T } | { at: Address, frame?: never, value: T }`.
An integer address means frames, including in `at`. Use `seconds` for a time key.
Use the same runtime from plain JavaScript. A compile-time check alone
cannot protect an edit read from a form or a script without types.
