# Signal Atlas

An eight-second fictional seafloor survey. The transect draws across the contour plate, the edit cuts to the echo profile, and the survey returns with a closer view. The film has a 960 × 540 canvas, a 24 fps edit, and a 48 kHz soundtrack.

Run `just example-assets` from `n4/` to generate the plate, echo field and soundtrack. Open with `just editor examples/signal-atlas --frame=42`, or render review frames locally.

```sh
just host-native
just example-assets
target/debug/n4 validate examples/signal-atlas
review=$(mktemp -d)
target/debug/n4 render examples/signal-atlas --frames 42,64,76,139,140,175,176 --out "$review/frames"
```

1. Change the orange stroke in [survey.nothing](survey.nothing). Compare frames 42 and 170. Both shots use the same curve and paint.
2. In [survey-reprise.nothing](survey-reprise.nothing), change the `detail` cut from local frame 12 to 16. The view now changes at film frame 144. The white station ring provides a fixed reference on the plate. The [top-level timeline](composition.timeline) owns the three shot boundaries. The reprise owns its camera selector, and the transparent station status keeps its own V2 placement.
3. At film frame 76 the signal lamp reaches its fourth local frame. The [analysis scene](analysis.nothing) contains the sounding placement. The [sounding scene](sounding.nothing) starts the instrument eight local frames later through an inline sequence.

After preparation, use `cp -RL` to make a self-contained copy with the shared font and generated media. Camera cut times, masks, stroke trim and nested sequence membership are easiest to edit in source today. [Editor coverage](../../wg/ncf-authoring.md)

## Asset provenance

The example and its source media are original N4 work released under [CC0 1.0](CC0-1.0.txt).

| Media | Origin |
| --- | --- |
| Contour plate, echo field and soundtrack | Original procedural art and synthesized pings. [Source generator](generate.py) |
| [N4 Grid Sans](assets/N4GridSans.ttf) | Drawn in this repository. [Font generator](../../fixtures/fonts/N4GridSans.ttf.py) |
| Station ring | The original ring outline, authored directly as a path in [the survey scene](survey.nothing). |
