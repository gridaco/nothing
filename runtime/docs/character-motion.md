# Animate two characters from one drawing

Make a little robot called Pip lean toward a sound. A second Pip reacts
six frames later and blinks. Both use the same drawing and the same gesture.
In the last edit, bring the second robot into sync without touching the first.

The film lasts two seconds at 24 frames per second. All the artwork comes
from shapes. You need three text files in one folder, with no images or fonts.

![At frame 18 the left robot is almost upright and the right robot tilts with closed eyes.](media/pip/18.webp)

*Frame 18. The right Pip reaches its peak and blinks.*

## Start an empty film

From an [Nothing checkout](../README.md#run-the-first-film), build the CLI and
move into a fresh folder. If you already have an absolute path in `NOTHING_BIN`,
start with the last two commands.

```sh
just host-native
export NOTHING_BIN="$(pwd)/target/debug/nothing"
film=$(mktemp -d)
cd "$film"
```

## Draw Pip and give it a gesture

Save this as `pip.nothing`. The shadow stays on the floor. The next group
holds the shell, antenna, face and eyes. Its pivot at (140, 138) is the
point the robot tilts around.

```xml
<scene width="280" height="256" frame-rate="24" background="#FFF3DFFF">
  <action id="tilt" dur="16f">
    <play begin="4f"/>
    <play begin="28f" rate="2"/>
  </action>
  <shape>
    <ellipse offset-x="140" offset-y="222" rx="67" ry="8"/>
    <fill><paint><solid color="#E7CAAAFF"/></paint></fill>
  </shape>
  <group pivot-x="140" pivot-y="138">
    <morph id="blink" min="0" max="1"/>
    <animate attributeName="rotate" action="tilt">
      <key frame="0" value="0" ease="linear"/>
      <key frame="8" value="-16" ease="linear"/>
      <key frame="16" value="0"/>
    </animate>
    <animate attributeName="translate-y" action="tilt">
      <key frame="0" value="0" ease="linear"/>
      <key frame="8" value="-14" ease="linear"/>
      <key frame="16" value="0"/>
    </animate>
    <shape>
      <path d="M136 48 H144 V96 H136 Z M110 172 H170 V199 Q140 215 110 199 Z"/>
      <fill><paint><solid color="#20324BFF"/></paint></fill>
    </shape>
    <shape>
      <circle offset-x="140" offset-y="47" r="15"/>
      <fill><paint><solid color="#EE624CFF"/></paint></fill>
    </shape>
    <shape>
      <rect offset-x="140" offset-y="138" width="196" height="54" corner-radius="19"/>
      <fill><paint><solid color="#EE624CFF"/></paint></fill>
    </shape>
    <shape>
      <rect offset-x="140" offset-y="134" width="168" height="124" corner-radius="46"/>
      <fill><paint><solid color="#37B9A0FF"/></paint></fill>
    </shape>
    <shape>
      <rect offset-x="140" offset-y="134" width="140" height="94" corner-radius="34"/>
      <fill><paint><solid color="#20324BFF"/></paint></fill>
    </shape>
    <group pivot-y="125">
      <morph-target morph="blink" scale-y="0.12"/>
      <shape>
        <rect offset-x="111" offset-y="125" width="18" height="32" corner-radius="9"/>
        <fill><paint><solid color="#ACFFE0FF"/></paint></fill>
      </shape>
      <shape>
        <rect offset-x="169" offset-y="125" width="18" height="32" corner-radius="9"/>
        <fill><paint><solid color="#ACFFE0FF"/></paint></fill>
      </shape>
    </group>
    <shape>
      <path d="M126 151 Q140 167 154 151"/>
      <stroke stroke-width="6" stroke-linecap="round">
        <paint><solid color="#FFCC63FF"/></paint>
      </stroke>
    </shape>
  </group>
</scene>
```

The **rig** is the connection between a control and the artwork it moves.
Here `blink` runs from 0 to 1. At 1 the eye group shrinks to 12% of its
height around y = 125. The smile is outside that group, so it stays put.

The **action** gives the rotation and lift tracks one local clock. Their
peak is local frame 8. The first play starts at scene frame 4, so Pip
leans furthest at 12. The second starts at 28 and runs twice as fast,
so the same peak takes only four more frames.

```sh
"$NOTHING_BIN" check pip.nothing
```

## Direct the second robot

Save this as `duet.nothing` beside `pip.nothing`. Each sequence shows one
copy for 48 frames. The second starts in the right half of the picture.

```xml
<scene width="560" height="256" frame-rate="24">
  <sequence href="pip.nothing" begin="0f" dur="48f" source-start="0s"/>
  <sequence href="pip.nothing" begin="0f" dur="48f" source-start="0s" translate-x="280">
    <performance inputs="tilt.delay=6f blink=0@16f,1@18f,0@20f"/>
  </sequence>
</scene>
```

The [saved performance](../../ncf/spec/performances.md#saved-performances)
delays both plays of `tilt` on the right copy.
Its eye control follows a separate recording. At frame 16 the eyes are
open, at 18 they close and at 20 they reopen. The delay leaves these
times alone. Both times and delays use the referenced scene’s clock.

![At frame 12 the left robot is fully tilted while the right robot is starting to lean.](media/pip/12.webp)

*Frame 12. The left Pip leads. Both eyes are still open on each robot.*

## Put the shot on a timeline

Save this as `composition.timeline` in the same folder. The row puts the
duet on video track V1 from project frame 0 through 47. The end at 48 is
exclusive. This shot starts at zero and all three files use the same
frame rate, so project and scene frames line up.

```text
#timeline 0.9
composition fps 24/1 size 560x256
[0,48) V1 duet.nothing
```

Validate the folder, inspect the placement and render a few frames into a
fresh directory. In the desktop viewer, open the folder and scrub to those
same frames.

```sh
"$NOTHING_BIN" check .
"$NOTHING_BIN" inspect .
review=$(mktemp -d)
"$NOTHING_BIN" render . --frames 0,12,18,20,32,38 --out "$review/before"
```

| Frame | Left Pip | Right Pip |
| ---: | --- | --- |
| 0 | Upright | Upright |
| 12 | Full tilt | Starting to lean |
| 18 | Almost upright | Full tilt with closed eyes |
| 20 | Upright | Returning with open eyes |
| 32 | Second full tilt | Waiting |
| 38 | Upright | Second full tilt |

## Change just one performance

In `duet.nothing`, change `tilt.delay=6f` to `tilt.delay=0f`. Leave
the blink values and the shared drawing untouched.

```sh
"$NOTHING_BIN" check .
"$NOTHING_BIN" render . --frames 0,12,18,20,32,38 --out "$review/after"
```

Compare the two directories. Both robots now reach their peaks together
at frames 12 and 32. At 18 the heads have the same angle, but only the
right robot blinks. The left half should be identical before and after
at every sampled frame.

To make **both** robots lean farther, change the rotation key at local
frame 8 in `pip.nothing`. To move only the second gesture for both robots,
edit its `play`. To move the whole shot, edit the [timeline row](../../timeline/spec/README.md).

Try the [owl and cat edits](authoring-trials/README.md) for a hop with independent wing tracks or a tail that bends with two bones.

## Choose a control for a larger character

| What you want to draw or change | Where to start |
| --- | --- |
| Blink, smile or turn the head | [Shape keys](../../ncf/spec/shape-keys.md) blend toward drawn targets. [Parameters](../../ncf/spec/parameters.md) give a named weight limits and let a performance set it. |
| Bend a sleeve around an elbow | Make the upper arm and forearm groups into bones. [Skinning](../../ncf/spec/skinning.md) assigns each point weights on those bones. [Correctives](../../ncf/spec/correctives.md) can restore the sleeve’s volume as the joint bends. |
| Plant a foot or carry a cup | [Inverse kinematics](../../ncf/spec/inverse-kinematics.md) turns two bones toward a target. [Performances](../../ncf/spec/performances.md) also cover following a hand while staying upright, aiming at a target and playing gestures. |
| Animate painted artwork | Use [meshes and warps](../../ncf/spec/painted-meshes.md) to bend a [still image](../../ncf/spec/still-images.md) and [clips](../../ncf/spec/clips.md) to keep an iris inside an eye. |
| Change drawings or layer order | [Poses](../../ncf/spec/poses.md) switch parts such as mouths. [Draw order](../../ncf/spec/draw-order.md) brings a hand in front of the face. |
| Let hair or earrings settle | [Springs](../../ncf/spec/springs.md) swing bone chains. [Parameter physics](../../ncf/spec/physics.md) drives weights from motion. |

Watch both films in the [character gallery](../examples/gallery.md).
Open [Wren](../examples/wren/README.md) to retime a wave on a full-body
rig or [Arcade](../examples/arcade/README.md) to turn a painted face.
Copy the whole project folder before editing so its scene references
keep working. Include Arcade’s `art/` folder with all the painted parts.

To redraw a layer, keep its transparent margins and pixel dimensions so
the mesh still bends at the same places. PNG and lossless WebP work well
for cutouts. A static SVG with a matching `viewBox` works for outlined
artwork. For a photograph, use the JPEG dimensions after orientation.
A single-image GIF uses its whole canvas, including transparent margins.

Pip’s shape artwork and the two Nothing renders are original to this guide
and dedicated to the public domain under [CC0](../LICENSES/CC0-1.0.txt).
