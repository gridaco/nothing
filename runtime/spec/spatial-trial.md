# Standalone spatial studio trial

Nothing can open a standalone `.nothing` with one NCF perspective camera and one `studio` in the namespace `https://nothing.graphics/ns/spatial-trial`. This experiment sits outside the Level 1 vocabulary. Other readers diagnose the studio as unsupported. [Recorder scene](../examples/recorder/studio/main.nothing)

For an earlier trial file, [convert a copy](../format/migrations/ncf.md#private-scene-extensions) before opening it.

The scene uses a pinhole camera, the native clip range, and a black canvas. Use `meters-per-unit` to relate the camera and light coordinates to the imported USD meshes, which the importer normalizes to metres and Y-up. The NCF camera's position and Euler angles can each carry one track with `fill="freeze"`. Key addresses must fall on the output frame grid, in either authored unit. The lens is static, and the camera takes no `filter` yet. Without tracks the scene has one still. The last authored camera key sets the last frame of an animated shot. [NCF perspective trial](../../ncf/rfcs/spatial-cameras.md) · [OpenUSD import profile](../adapters/openusd/PROFILE.md)

| Studio field | Meaning |
| --- | --- |
| `samples` | Required samples per pixel for Final. Both renderers use eight bounces and a seed derived from the frame key and seed zero. N3 uses a spatial filter. Cycles uses its denoiser and clamps indirect light at ten. |
| `mesh` | Import a rigid USD stage or prim. `href` is relative to the shot file and `prim` is an absolute USD prim path. The asset owns its default pose and materials. |
| `rect-light` | One-sided area light using a three-number `center` and `aim`, a two-number `size`, a nonnegative `intensity` in scene-linear radiance, and an opaque sRGB `color`. Points and lengths are expressed in the shot's scene coordinates. |

Put at least one mesh and one light in the studio. The studio is the entire picture.
The Apple silicon package uses a raster Draft while moving and [N3](../adapters/n3/README.md)
for Final. Set `NOTHING_3D=n3-live` to trace the Draft too. The renderer is a
process choice. The file stores no backend preference. Headless `render --final`
and movie export require a finished picture. An unavailable renderer or
unsupported material fails the request. A checkout can also use the
[Cycles adapter](../adapters/cycles/README.md).
