# Wren

Wren marches in place and gives two waves. The first is quick. The second
hangs in the air for three seconds. Both use the same hand drawings and
arm movement.

[Watch the film](../../docs/media/wren/preview.mp4) · [Timeline](composition.timeline) · [Scene](wren.nothing) · [Cover](thumbnail.nothing)

## Delay the second wave

Open this folder in Nothing. In a copy of [wren.nothing](wren.nothing), find
the two plays at the top. Leave the first alone. On the second, change
`begin="184f"` to `begin="190f"`. At 24 fps that moves the wave a quarter
second later.

| Project frame | What to compare |
| --- | --- |
| 94 | The first wave still plays at double speed. |
| 210 | The [open palm](../../docs/media/wren/poster.webp) becomes a [curled hand](../../docs/media/wren/edit.webp). The raised shoe stays in the same place. |
| 218 | The delayed wrist reaches the angle it used to reach at 212. |

One play moves ten tracks together. Their keys stay beside the arm,
sleeve and hand. The feet and ponytail follow the original scene clock.
The film runs 288 frames at 720 × 1080.

To inspect a copy from this folder with the Nothing CLI on your path, run
these commands before and after making the edit.

```sh
nothing check .
review=$(mktemp -d)
nothing render . --frames 94,210,218 --out "$review/frames"
```

## Source

This film adapts the [march study](../../../ncf/rfcs/rig-primitives/acting/README.md)
from the [Wren scene](../../../ncf/rfcs/rig-primitives/wren.nothing).
The drawing is part of the XML. It needs no fonts or external media.
The [study notes](../../../ncf/rfcs/rig-primitives/studies.md#two-editable-scenes)
describe an original character traced from a generated concept with
additional drawn parts. Nothing dedicates its rights in Wren’s drawing,
film and rendered frames to the public domain under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
