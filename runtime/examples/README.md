# Example films

Watch [Wren and Arcade in the character gallery](gallery.md) and compare a single edit at the same frame.

## Editable projects

| Example | Edit to try |
| --- | --- |
| [Wren](wren/README.md) | Delay the second wave by six frames. Compare the hand at frame 210 while the feet keep marching. |
| [Arcade](arcade/README.md) | Reverse one head-turn key at frame 24. Watch the painted face, fringe and earrings move. |
| [Route Card](route-card/README.md) | Reroute a polyline and watch its vertex waypoint and contour-following arrow update in both timeline uses. Run `just demo` to play it. |
| [Hinge Study](hinge-study/README.md) | Scrub the animated NCF transform reference. Change a mount, spin a child on an orbiting arm, or slip one copy of a shared part. Each chapter shows the XML that drives it. |
| [Tide Table](tide-table/README.md) | Change high water and watch the readout and buoy follow the surface. Give the buoy a different drift by editing its own bounds locator. |
| [Night Glass](night-glass/README.md) | Focus the light behind the frosted coating, retime its reflection, or edit the word cut through the glass. |
| [Signal Atlas](signal-atlas/README.md) | Reframe a reprise of shared artwork in a full three-shot edit with nested timing and a soundtrack. |
| [Mist Cuts](mist-cuts/README.md) | Open a trimmed nested edit, follow it into a single-track cut, then compare the same keyed scene across several uses. |
| [UI Assembly](ui-assembly/README.md) | Cut between three perspective cameras and pull focus from the incoming strokes to the junction label on a tilted plane. |
| [AV](av/README.md) | Change when a clip appears in the 3×2 video grid, or reposition a cell. |
| [Koi Pond](koi-pond/README.md) | Drag one anchor of a brushed koi's route. Its body bends along the new curve while its head and tail fin keep their shape. Or stop a ripple's brush after exactly one lap. |
| [Offbeat](offbeat/README.md) | Switch the opening brush from progressive reveal to refitting, or double the size of the dots in the closing trail without moving their centers. |

Run `just projects` to list the film folders and `just examples-check`
to validate their project entry points. The check prepares Signal Atlas's
generated media first. Use `cp -RL` for a self-contained copy under
`.local/examples/` and open it with `just editor PATH`. Example scenes
request installed fonts by family. UI Assembly uses Menlo for its route IDs.

## Character performances

Open `just editor examples/wren --frame=210` from `runtime/` to start at the
second wave. Each character film has an animated cover and a timeline
marker at the comparison frame. Both project guides link to native
renders of the original frame and the same frame after a single edit.
See the [artwork records](../docs/assets.md) before redistribution.

The [character film check](../tools/character-films.py) validates each
project, its cover and a temporary copy with the edit applied. After
`just host-native`, run `python3 -B tools/character-films.py` from `runtime/`.
Add `--render` on a Mac with Metal and FFmpeg to compare the two takes
and the cover. For a full rebuild of the [preview media](../docs/media/),
install `cwebp` and FFmpeg with `ffprobe` and `libx264`, then run

```sh
cargo build --locked --release -p nothing-engine --no-default-features --bin nothing
python3 -B tools/character-films.py --binary target/release/nothing --previews
```

Review the outputs and update the [media inventory](../docs/media.sha256)
when replacing published preview files.

## Spatial reference

Start with [Afterglow](afterglow/README.md). Change a light on the television and follow it into a reflection. On Apple silicon, [N3](../adapters/n3/README.md) draws the live Draft, the progressive preview and the Final. [Recorder](recorder/README.md) offers a longer camera move around an imported model. [Aperture](aperture/README.md) checks the same path with a still.

Each example includes a `thumbnail.nothing` cover. Open a project once to see
its cover in Recent Projects. AV and Aperture use stills. The other covers
animate on hover when motion is enabled. [Project cover convention](../format/spec/project-format.md#optional-project-cover)

## What a public example is

Follow the [example and documentation standard](../docs/example-standard.md) for film previews, a copyable tutorial and independent validation.

A public example is short and shows one idea well. It has a subject of its own, a frame worth looking at, and a specific edit for the reader to try, with the frames to compare. A whole film belongs here only when it is a template.

The action should read on first viewing, before the viewer knows how the film works. Put technical edge cases in the relevant specification with a minimal example.

Maintain the editable examples with the current format and record the results of `just examples-check` after a format change.

## Choosing a production recipe

Start from a technique that worked in a reference study. A kinetic headline can hand emphasis from one word to the next through timed offsets and color changes. An editorial explainer can draw a route across a textured map, cut in to a detail and keep the ink registered through a camera move. Both are good briefs for a public example. Use cleared source material, write the copy for the new subject, and give the contributor a specific edit to try. Judge the result by how well the motion reads and how naturally that edit works.

Public submissions need the editable project, source or reproducible generator, and an asset-by-asset origin and license. See the [contributor guide](../CONTRIBUTING.md).
