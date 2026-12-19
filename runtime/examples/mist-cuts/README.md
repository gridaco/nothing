# Mist Cuts

A 10.5-second mist study cuts between footage and an animated drift diagram.
Use it to review how the editor moves between cuts, nested timelines, and
scene layers. The same footage and scene appear at multiple depths.

Initialize the pinned fixtures submodule from the repository root with
`git submodule update --init --checkout third_party/externals/fixtures`.
From `runtime/`, open `just editor examples/mist-cuts --frame=84`. To make edits,
copy the film with `cp -RL examples/mist-cuts .local/examples/mist-cuts`
after creating `.local/examples`, then open the copy.

## Review the timeline

| View | What to inspect |
| --- | --- |
| [Mist Cuts](composition.timeline) | `V1` has a raw movie, two uses of Passage, and a direct use of the motion scene. `V2` carries a label over the first picture gap at frames 48–59. The gap at 132–143 is empty. `A1` carries the opening cue and `A2` starts muted. |
| [Passage](passage/composition.timeline) | Open the placements beginning at film frames 60 and 144. Their in-points are 12 and 36. Both use the same child edit. The `A1` cue and its marker at child frame 18 fall inside the first use only. The `Motion study` range projects to film frames `[84,114)` and `[144,174)`. |
| [Inserts](passage/inserts/composition.timeline) | Open Inserts from Passage. This one-track timeline still has a picture cut. At film frames 71 and 72 in the first use of Passage, compare the movie and the animated scene across that cut. |
| [Motion scene](motion.nothing) | Open the scene from Inserts, Passage, or the root. The timed movie inset and the drift diagram are scene layers. In the diagram, inspect the moving group’s X and Y properties and the ring’s opacity. All three have a key at scene frame 36. Open `motion.nothing` directly to compare the full scene against each trimmed use. |

In a copy, change the second Passage row from `in 36` to `in 24` and compare
film frame 144. The second view now starts at the Inserts cut. The first use
keeps its timing. Then change the moving group's frame-36 Y value in
`motion.nothing` from `-300` to `-200`. Compare film frames 72 and 234.
Both sample scene frame 36. The dot sits lower in both pictures.

The scenes and artwork are original to Nothing and dedicated under
[CC0 1.0](../../LICENSES/CC0-1.0.txt). The mist plate is **Rolling Mist
Clouds** from Free Nature Stock, supplied by the pinned fixtures submodule
under CC0 1.0. The audio cue is synthesized for the starter film.
[Footage source record](https://github.com/gridaco/fixtures/blob/main/video/rolling-mist-clouds-4096x2304.mp4.txt) ·
[Audio cue provenance](../../docs/assets.md)
