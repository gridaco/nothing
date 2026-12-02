# Worked example — Depth of field with a spatial camera

**Status — Optical behavior ratified, 2026-12-02.** The worked route exercises the accepted focus model. A three-mark fixture makes the focus pull reproducible. The XML below illustrates the candidate spellings, units and defaults used in the trial. The spatial camera RFC supplies the proposed projection and clipping conventions. [Ratified optics](../spec/perspective-camera-optics.md) · [Run the focus trial](../conformance/README.md#perspective-focus-pull) · [Scene camera RFC](spatial-cameras.md)

## Proposed authoring inputs

| Owner | Field | Default | Meaning |
| --- | --- | --- | --- |
| Spatial scene | `meters-per-unit` | 0.001 | Meters per scene coordinate unit, equally on all three axes. This static document setting connects layout distances to the lens. |
| Perspective camera | `f-stop` | 0 | Positive values give the dimensionless f-number. Zero selects a pinhole with all depths sharp. Exposure is independent of this setting. |
| Perspective camera | `focus-distance` | 1000 | Axial distance from the optical center to the focus plane, in scene units. It remains editable at f-stop zero. |

Scale is a static scene setting. The lens values belong to the perspective camera and follow its scene clock. To set focus from a picked point, sample its axial camera depth. At f-stop zero the underlying perspective view remains sharp. A segment with exactly one zero endpoint must use hold interpolation. Positive-to-positive segments interpolate in f-numbers. Diagnose an invalid owner or range at the sampled time. An unsupported optical effect follows ordinary strict and best-effort diagnostics. [NCF diagnostics](../spec/README.md#diagnostics-and-evidence)

## UI Assembly focus pull

The camera looks from the origin down the negative Z axis. One scene unit measures one millimeter in this example. The tilted plane puts the two ends of the 600-unit route at depths of 1000 and 1300 units. The horizontal offset keeps both ends inside the picture.

```xml
<scene width="1920" height="1080" frame-rate="24" camera="shot"
       meters-per-unit="0.001" background="#101012FF">
  <camera id="shot" projection="perspective"
          position-x="0" position-y="0" position-z="0"
          focal-length-mm="50" sensor-width-mm="36"
          f-stop="2.8" focus-distance="1000">
    <animate attributeName="focus-distance" fill="freeze">
      <key frame="0" value="1000" ease="linear"/>
      <key frame="24" value="1300"/>
    </animate>
  </camera>
  <plane translate-x="-225" translate-z="-1000" rotate-y="30">
    <shape>
      <path d="M0 0 H600"/>
      <stroke stroke-width="2"><paint><solid color="#E5E3DBFF"/></paint></stroke>
      <shape along="0">
        <text x="0" y="-10" font-family="Menlo" font-size="17">SQ-014</text>
        <fill><paint><solid color="#E5E3DBFF"/></paint></fill>
      </shape>
    </shape>
  </plane>
</scene>
```

## Optical reference

The worked calculation evaluates the ratified fixed-framing camera with a uniformly sampled circular aperture. Use the pinhole projection from the [camera RFC](spatial-cameras.md#coordinates-projection-and-clipping). Focusing changes which rays converge on that point. The projection scale g stays fixed during a focus pull. This is a deliberate graphics-camera convention that omits lens breathing. It permits a match cut or title to keep its framing during a focus edit. [Projective camera and finite-aperture construction](https://pbr-book.org/4ed/Cameras_and_Film/Projective_Camera_Models)

Let S be the sampled focus distance, and A the entrance-pupil diameter in scene units. For positive f-stop,

```text
A = focal-length-mm / (f-stop * 1000 * meters-per-unit)
circle diameter in viewport units = g * A * abs(1/d - 1/S)
```

This diameter describes an isolated point at axial depth d. All points at d = S remain sharp, including off-axis points. For a picture sample (U,V), the point it sees on the focus plane in camera coordinates is ((U−W/2)·S/g, (V−H/2)·S/g, −S). Average the rays from a uniformly sampled disk of diameter A at z = 0 through that point. At f-stop zero use the central ray. The worked effect is defined only for a perspective view.

This construction defines depth of field at occlusions, where a blur diameter alone is insufficient. For each ray, intersect the planes inside the clip interval, sample their artwork, and composite the hits from far to near over the scene background using ordinary NCF normal source-over. At exactly equal depth, the later plane in document order paints over the earlier one. A covered sample can reveal different background artwork through different parts of the aperture. Convert each completed ray color from its NCF color representation to premultiplied linear sRGB, then average color and alpha over the disk. Encode once after averaging. Transparent edges must retain their coverage without a dark matte. A spatially constant field retains its color and alpha at every aperture.

A renderer may use depth-aware passes, aperture sampling or a combination. The perspective camera owns the lens settings and the renderer chooses the approximation. The author supplies ordinary artwork. The portable contract introduces no shader stage, depth texture or device-specific quality setting. A public shader input would separately need to define depth encoding, coordinates, transparent coverage and access to occluded surfaces.

## Checks for this example

| Case | Expected observation |
| --- | --- |
| Tilted route above | Start, middle and end project at x ≈ 360.00, 1040.71 and 1564.34, all at y = 540. At frames 0, 12 and 24 their respective depths 1000, 1150 and 1300 are sharp. Their centers stay fixed during the pull. At frame 0 the far point's blur diameter is ≈ 10.99. |
| Lens, scale and framing | Doubling f-stop to 5.6 halves that diameter. Doubling meters-per-unit alone also halves it at fixed scene coordinates. Changing focal length from 50 to 25 halves the projected offset from center. |
| Pan, roll and off-axis focus | A camera translation of +10 on x shifts a point at d = 1000 left by 26.67 in the example lens. At +90° roll a point formerly 100 units right of center moves 100 units above it. Two points at the same axial depth sharpen together. |
| Coverage and hidden color | Place an opaque near red stripe over an opaque far blue field. All aperture rays blocked yields red. All clear yields blue. At partial visibility both colors contribute and alpha stays one. Repeat over a transparent background. Partial coverage gives partial alpha and straight red after unpremultiplication. |

Edit a focus key and confirm that the route, attached copy and second camera (if present) survive the edit. Check invalid camera owners and a linear zero-to-positive f-stop segment. On a cut, the incoming camera supplies its own focus settings. A referenced scene resolves its lens effect before the parent sees its picture. The listed diameters are ideal point footprints before pixel integration. The runnable fixture checks the rendered centers and changing sharpness. [Focus trial checks](../conformance/README.md#perspective-focus-pull)

## Optical decisions for review

- **Units and defaults.** OpenUSD supplies interoperable meanings for focal length, horizontal film aperture, f-number and focus distance. Its filmback and focal length use tenths of a scene unit. This proposal gives the lens fields explicit millimeters and uses scene units for placement and focus. Is 1 mm per unit a useful default for editable UI, or should a scene using physical optics declare its scale explicitly? [OpenUSD camera schema](https://openusd.org/release/api/class_usd_geom_camera.html)
- **Focus controls.** After Effects distinguishes setting focus to a layer once from linking focus to it over time. Godot also offers practical near/far blur ranges. The draft chooses one animatable axial distance and a circular aperture. Would a real shot require tracked focus, independent near/far falloff or shaped bokeh for a first release? [After Effects camera commands](https://helpx.adobe.com/after-effects/desktop/work-with-layers/camera-layer/cameras-lights-points-interest.html) · [Godot practical camera](https://docs.godotengine.org/en/stable/classes/class_cameraattributespractical.html)
- **Preview and final.** Blender EEVEE combines depth-aware post-processing and aperture sampling under camera-owned optical settings. The ideal ray construction above gives both paths a common target. For renderer conformance, qualify numerical image tolerances on thin strokes, transparency and moving occlusion boundaries at editor and export resolutions. [EEVEE depth of field](https://docs.blender.org/manual/en/latest/render/eevee/render_settings/depth_of_field.html)
