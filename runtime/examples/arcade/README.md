# Arcade

Arcade glances sideways, turns her head and blinks. Her earrings and
hair keep moving after the turn. The four-second portrait runs at 24 fps
on a 960 × 920 canvas.

[Watch the film](../../docs/media/arcade/preview.mp4) · [Timeline](composition.timeline) · [Scene](arcade.nothing) · [Cover](thumbnail.nothing)

## Turn the other way

Open this folder in Nothing. In a copy of [arcade.nothing](arcade.nothing),
find `<morph id="turn"` near the top. Change `frame="24" value="0.92"`
to `frame="24" value="-0.92"`. Keep the rest of the key intact.

| Project frame | What to compare |
| --- | --- |
| 8 | Watch the eyes lead the head. Their separate `look` track stays intact. |
| 24 | The face turns from [screen right](../../docs/media/arcade/poster.webp) to [screen left](../../docs/media/arcade/edit.webp). Watch the ears and the outline of the jaw. |
| 38 | The eyelids still close on the same beat. |

The turn deforms painted layers at different depths. The pixel heart
on the jacket stays put. The earrings follow the earlobes and swing
as the head settles.

To explore the other controls, try `pitch` for a nod, `tilt` for a sideways
lean or `look` for the gaze. Each iris clips to its own eye white. The
`mouth` control chooses a drawing, while `jaw` opens the lips and moves
the shadow on the neck.

To compare a copy with the Nothing CLI on your path, run these commands from
this folder before and after the edit.

```sh
nothing check .
review=$(mktemp -d)
nothing render . --frames 8,24,38,68 --out "$review/frames"
```

## Source

Arcade V3 combines details from Nothing’s [original image-generated portrait](../../../ncf/rfcs/rig-primitives/README.md#artwork)
with new vector drawings of the face, ears, nose, shadows, side locks
and neck. The artist projected the head turns into ordinary 2D targets
when building the rig. Playback needs only the scene and its 51 PNGs.
Nothing dedicates its rights in the artwork, film and rendered frames to
the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

Keep the `art/` folder beside the scene. The download includes every
texture. In a repository checkout, eight PNGs are shared with the
original study. Run `cp -RL examples/arcade /path/to/copy` from `runtime/`
to take a self-contained copy.
