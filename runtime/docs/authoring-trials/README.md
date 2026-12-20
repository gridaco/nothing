# Two character rigs built from the manual

Two independent agents started at the text index of a local production build
on 14 December 2026. Each received a different brief and an empty folder.
They could read the staged public guides and use text or XML tools. Neither
saw the implementation, downloaded an example or ran the engine before submitting
the original, an edit and frame predictions.

Both submissions rendered on their first attempt. Try the same edits below.

## Moonrise · direct one owl

![The right owl has reached the top of its hop, with both eyes shut. The left owl is descending.](../media/trials/moonrise.webp)

*Frame 14 at 24 fps. Only the right owl blinks.*

Keep the [timeline](moonrise/composition.timeline), [shot](moonrise/moonrise.nothing)
and [owl](moonrise/acorn.nothing) together. The `hop` action lifts the body
and rotates both wings. Its first play starts at frame 2. The second starts
at 26 and runs twice as fast. The left owl peaks at 10 and 30. The right
one peaks at 14 and 34.

In the last sequence of `moonrise.nothing`, change `hop.delay=4f` to
`hop.delay=0f`. Keep the blink recording. At 14 the two owls now have
the same height and wing angles. The right eyes remain shut. The original
and edit also coincide at frames 12 and 32, when the two owls would have
passed each other at the same height.

Across 48 frames the author predicted 28 differences. The renderer found exactly
those frames, 3–11, 13–21, 27–31 and 33–37 inclusive. Every pixel on
the left stayed fixed between the two takes.

The author used the [film guide](../../llms.txt), [Pip tutorial](../character-motion.md),
[compact scene guide](../../../ncf/llms.txt), [timeline](../../../timeline/spec/README.md),
[performances](../../../ncf/spec/performances.md), [parameters](../../../ncf/spec/parameters.md)
and [shape keys](../../../ncf/spec/shape-keys.md). One ambiguity surfaced.
A bounded blink control can accept saved values even when the drawing has
no keyframes. The parameter reference now says so explicitly.

## Glowtip · bend a skinned tail

![A smiling turquoise cat lifts the gold star on the tip of its tail.](../media/trials/glowtip.webp)

*Frame 12 at 24 fps. The star is attached to the moving bone.*

Open [glowtip.nothing](glowtip.nothing). Find the path with
`bones="root tip"`. Its first points stay on the root. The middle
control points split their weight equally between the two bones. Points
around the end follow the tip. The star is drawn inside the tip group.

In that group change the frame 12 rotation from `value="-80"` to
`value="-40"`. Render 0, 6, 12, 18 and 24. At 12 the star moves from
approximately (357, 193) to (406, 222). The softer peak matches the
original halfway pose at frames 6 and 18. The original and edited poses
match at both ends.

The author used the complete film and scene format text exports, including
the [skinning chapter](../../../ncf/spec/skinning.md). We sampled the
predicted star location at every frame of both takes. The face and tail
base stayed fixed throughout.

## Repeat the checks

The files here are the original submissions. The [verifier](../../tools/check-authoring-trials.py)
replays the single-value edits in temporary copies. With a built Nothing CLI,
Metal and FFmpeg, run this from `runtime/`.

```sh
python3 -B tools/check-authoring-trials.py --render
```

The check renders 146 frames in all. Omit `--render` for source validation
alone. The trials establish that these authors could create and revise a
vector character and a skinned path. Building a complete painted rig from
a new set of layered artwork is a separate task.

The two characters and their scene artwork were drawn directly in XML for
these trials. The project dedicates the artwork and two rendered stills to
the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).
