# Arcade

Arcade glances sideways, turns her head and blinks. Her earrings and
hair keep moving after the turn. The four-second portrait runs at 24 fps
on a 960 × 920 canvas.

[Watch the film](../../docs/media/arcade/preview.mp4) · [Timeline](composition.timeline) · [Scene](arcade.nothing) · [Cover](thumbnail.nothing)

## Turn the other way

Open this folder in N4. In a copy of [arcade.nothing](arcade.nothing),
find `<morph id="turn"` near the top. At **frame 24**, change
`value="0.92"` to `value="-0.92"`. Keep the rest of the key intact.

| Project frame | What to compare |
| --- | --- |
| 8 | Watch the eyes lead the head. Their separate `look` track stays intact. |
| 24 | The face turns from [screen right](../../docs/media/arcade/poster.webp) to [screen left](../../docs/media/arcade/edit.webp). Watch the lock of hair nearest the cheek. |
| 38 | The eyelids still close on the same beat. |

The turn deforms painted layers at different depths. The jacket and the
pixel heart give you a fixed reference for the direction of the turn.

To compare a copy with the N4 CLI on your path, run these commands from
this folder before and after the edit.

```sh
n4 check .
review=$(mktemp -d)
n4 render . --frames 8,24,38,68 --out "$review/frames"
```

## Source

This project uses the [original Arcade scene](../../../ncf/rfcs/rig-primitives/arcade.nothing)
and its [30 painted parts](../../../ncf/rfcs/rig-primitives/art/parts.txt).
The [artwork record](../../../ncf/rfcs/rig-primitives/README.md#artwork)
documents the image-generated character and the project's CC0 dedication
for the textures and original preview. The new previews render this timeline.

Keep the `art/` folder beside the scene. In a repository checkout the PNGs
are relative links. Run `cp -RL examples/arcade /path/to/copy` from `n4/`
to take all 30 textures with you.
