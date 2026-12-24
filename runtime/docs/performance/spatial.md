# Spatial rendering

Separate projected NCF artwork from imported geometry. A camera move can
preserve an asset while changing visibility, sampling density and material
inputs. Compare a fixed view, a moving camera and a return to the original
view at the same time.
For an editable projected shape, also check that its visible controls still
map to the intended local coordinates.

## Scene preparation and refinement

For history effects, check cold and out-of-order seeks and verify that history clears at cuts. For spatial scenes, separate import, material preparation, GPU passes, and composition. Alternate two cameras with the same model, then remove an object matte to compare coverage passes and scratch memory. [Spatial coverage](../../engine/spatial/README.md)

For imported geometry, verify the [scene and renderer boundaries](../../engine/spatial/README.md)
before changing import, GPU residency or live texture sampling. Vary
geometry, lighting and the clock of a live surface independently. Check
depth, coverage and material bindings, then compare a restored scene
with a fresh render.

Where a [spatial trial](../../spec/spatial-trial.md) permits a Draft,
time the first useful view and convergence to the required Final separately.
Interrupt a trace, move to another sample and return. A completed picture
must match the current inputs and recipe before reuse. Verify a required
Final succeeds or reports its failure when the adapter is unavailable.
Review [the spatial pass](../../engine/src/render/gpu/spatial.rs) and
[trace cancellation](../../engine/src/render/path_trace.rs).

## Planes and the lens

Planes in an NCF scene are painted flat first. Then the painter follows
rays from the lens through every pixel and reads what they meet.
[What planes mean](../../engine/paint/picture/src/space.rs) ·
[How they are painted](../../engine/paint/wgpu/src/lens.rs)

Measure the two steps apart.

- **Painting planes.** Each visible plane is cut into
  [parts](../../engine/paint/wgpu/src/lens/part.rs) by distance. A part
  gets an image with two pixels for each pixel of the picture, as large as
  what is seen of it and no larger. A floor that runs to the horizon needs
  a few images of about the picture's size. Compare their pixels with the
  picture's. Effects on a plane are painted once for each part.
  [How finely its artwork is described](../../engine/src/render/ncf/pixel_grid.rs)
  only changes in steps of two, so what stands on a plane stays the same
  while the camera moves.
- **Following rays.** A finished frame follows 16 rays for each pixel
  through a sharp lens and 64 through an open one, and a draft a quarter.
  A ray looks only at the planes on which its
  [tile](../../engine/paint/wgpu/src/lens/tiles.rs) of the picture can
  meet something, from near to far, and stops when nothing shows through
  any more. See-through planes in front of each other cost the most.
  Behind an open lens a ray reads four points of each plane that is in focus
  or nearly so, and one of a smaller copy farther away from it. With fewer,
  thin lines would look too bold or too faint.
- **Taking turns.** What could keep the graphics card busy for longer than
  about 15 milliseconds is divided into
  [several passes](../../engine/paint/wgpu/src/works.rs). Each paints small
  boxes all over the picture, so that every part of the card has something
  to do. A pixel can't be divided. If dozens of see-through planes cross
  behind it, it follows fewer rays, and that spot gets a bit rougher.
- **Out of focus.** Few rays are enough for a wide blur, because they read
  [smaller copies](../../engine/paint/wgpu/src/lens/album.rs) of the
  images. A part that is only seen far out of focus is painted in fewer
  passes too.

Vary the number of planes separately from how they cover each other. With
the tiles, one frame of 100 cards behind an open lens took 0.23 seconds
on an Apple M4 Pro, from the start of the program to the PNG. Without them
it took 8.9.

A plane or a part of one that nobody sees isn't painted. Move finite
artwork off the frame and check that its images shrink with what is seen.
Include glyph outlines and nested transforms, and compare with a
[tracer](../../engine/paint/wgpu/src/paint/tests/space.rs) that follows
rays through the description itself.

### Ideas for later

- Planes that face the camera through a sharp lens could be painted
  straight into the picture, from far to near. That is the most common
  shot with planes, and it would cost as much as a flat scene.
- The images of a plane could stay between frames while only the camera
  moves. They would need a grid that belongs to the plane, with the
  number of pixels rounded to powers of two, so that a small move asks
  for the same images again.
