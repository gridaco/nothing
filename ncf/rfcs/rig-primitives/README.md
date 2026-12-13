# Rig primitives

Drafts of the primitives a painted VTuber rig study found missing, modelled on Live2D Cubism:
draw order apart from the tree, part switching, clips by other drawables, and parameters with
physics. Each has a draft chapter in the specification, cases, and a scene here.

A small painted head, cut into [meshes on warps](../../spec/painted-meshes.md), shows each drafted rig primitive. The parts are
painted by [make_art.py](make_art.py) and the scenes are written by
[build_examples.py](build_examples.py). Render a scene's turn as a video from the repository
root:

```sh
ncf-preview ncf/rfcs/rig-primitives/draw-order.nothing --frames 0..95 --png -o - \
  | ffmpeg -f image2pipe -framerate 24 -c:v png -i - draw-order.mp4
```

- [Draw order](draw-order.nothing). The brows ride the face warp but paint over the bangs. Each
  side lock passes behind the face as its side turns away: a target on its `order`. Sample
  frames 0, 24 and 60. [Draw order](../../spec/draw-order.md)

- [Poses](poses.nothing). Three mouths take turns on the turning head. A held weight picks
  one, and the pose fades it in over 0.2 s. A switch from the first mouth to the third never
  shows the second. [Poses](../../spec/poses.md)

- [Clips](clips.nothing). The irises look about inside the eye whites, clipped by them, and
  the bang shadow stays on the face. Each clip follows its source on the face warp while the
  clipped part rides its own. [Clips](../../spec/clips.md)

- [Host](host.nothing). Draw order, poses and clips on one head, with `turn`, `look` and `mouth`
  as parameters and no keys. [host.args](host.args) holds what a face tracker would send:

  ```sh
  ncf-preview ncf/rfcs/rig-primitives/host.nothing $(cat ncf/rfcs/rig-primitives/host.args) \
    --frames 0..95 --png -o - | ffmpeg -f image2pipe -framerate 24 -c:v png -i - host.mp4
  ```

  [Parameters](../../spec/parameters.md)

- [Physics](physics.nothing). The host-driven head with two springs that write morphs. Each
  reads `turn` as a sideways move of the head and bends its side lock's lattice from two
  weights: a sway from the root and a flick at the tip. Render it with host.args as above.
  [Physics](../../spec/physics.md)

The original artwork is dedicated to the public domain under CC0-1.0.
