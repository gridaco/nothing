# Authored shader sketches

**Research only.** These thirteen cases ask what an author should be able
to change after the first render. They introduce no [NCF](../../spec/README.md)
feature, shader language or SDK interface.

## First comparison

Start with the [N4 dry ink effect](../../../n4/fixtures/projects/creator/dry-ink.wgsl).
It attenuates a supplied color at a local pixel. The [GPU tests](../../../n4/engine/src/render/gpu.rs)
exercise effects on isolated sources. Compare that with generating color
inside a fill or stroke. Keep the outline solid when only the fill changes.
On an isolated title, check the outline changes with the rest of the title.

[Marble fill](cases/07-marble-fill.md) needs no source picture. [Dry ink](cases/06-dry-ink.md)
asks a harder question about stroke coordinates and a page texture. First
try the same pointwise function in both roles. Only add geometry inputs
if the brush edit still demands them. A backdrop, a transition and a
history of earlier frames each need a separate access decision.

## Edits to try

| Sketch | Job | What to compare |
| --- | --- | --- |
| [01 — Halftone](cases/01-halftone.md) | Print video as dots in lettering | Halve preview resolution. Compare the same dot centers and diameters in document space against a scaled export. |
| [02 — Liquid glass](cases/02-liquid-glass.md) | Bend threads under glass | Move a thread from behind the glass to the foreground. Only the earlier layer should bend. Check the edge of the allowed sample region. |
| [03 — Bloom](cases/03-bloom.md) | Let just the hot title bloom | Keep a white card beside an emissive stroke. Vary the stroke above white and test where the blur extends beyond the source. |
| [04 — Lookup-table grade](cases/04-lut-grade.md) | Grade several shots with one table | Replace one look file in place. Compare shadows and highlights across cuts and check the color space on each side of the lookup. |
| [05 — Film grain](cases/05-film-grain.md) | Enlarge a held frame of grain | Seek away and back. Compare the same seed and source frame at delivery scale, then change just the seed. |
| [06 — Dry ink](cases/06-dry-ink.md) | Run a brush dry along a curve | Lengthen the stroke, then split it. Compare distance along and across the join against a stretched brush profile. Keep paper fibers fixed to the page. |
| [07 — Marble fill](cases/07-marble-fill.md) | Use marbled ink in type and on a sheet | Reuse the paint on both owners. Zoom, move the lettering and compare the edge against a mask applied once. |
| [08 — Ink wipe](cases/08-ink-wipe.md) | Wipe between two shots | Reverse the two shots. Read the matte as arrival times and verify that color management does not change the transition order. |
| [09 — Afterglow](cases/09-afterglow.md) | Let a fading trail follow a launch | Seek cold into the trail and compare with sequential playback. Change a frame inside the previous 32 frames and one outside that range. |
| [10 — Kaleidoscope](cases/10-kaleidoscope.md) | Twist reflected wedges of a shot | Compare tiled output with an entire frame at maximum twist. A sample may land far outside its destination tile. |
| [11 — Chroma key](cases/11-chroma-key.md) | Replace sky behind a lattice | Inspect the matte and the composite separately. Check semi-transparent edges, blue spill and loss of thin lines after the background changes. |
| [12 — Auto exposure](cases/12-auto-exposure.md) | Match exposure across a cut | Compare a tile and the same area of a full frame. Both need the same whole-picture measurement. Compare with a keyed exposure. |
| [13 — Loupe](cases/13-spotlight.md) | Follow a pointer with a magnifier | Retime the recording and its pointer data together. Check registration at the rim, pointer interpolation and resolution under magnification. |

## How to read the sketches

The code blocks preserve the trial shader bodies and declarations. The
names are placeholders. They require translation to run as WGSL. The
browser experiment mapped parameters to uniforms, prepared auxiliary
pictures, computed whole-picture values, replayed prior frames and supplied
shape coverage. Its scene code provided the artwork, timing and assets.

The experiment used one shader per scene, 8-bit footage and layers
premultiplied in display space. It simulated brighter emission separately.
It repeated edge pixels and did not enforce the declared sampling reach.
Those limits keep the sketches from establishing color accuracy, safety,
performance or parity with N4. This collection contains the design inputs
only. It excludes the prototype browser, external media and review captures.

For each trial, keep an ordinary control such as a mask, brush or keyed
grade. Record the first edit where it diverges. Compare a cold seek,
continuous playback and pre-encode pixels with the same inputs and scale.
Separate host responsibilities from anything a file needs to preserve.
