# Font resolution cases

Use the same [editable caption](caption.nothing) in each environment. Supply the [arithmetic face](../attached-drawables/arithmetic.ttf) as NCF Arithmetic 400 and [regular PT Serif](../../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf) as PT Serif 400 wherever indicated. Disable other faces for these observations. The arithmetic face has a 600-unit advance per ASCII letter in a 1000-unit em and lacks Cyrillic.

| Environment or edit | Observable result |
| --- | --- |
| Both faces, PT Serif available for fallback | The two square A glyphs occupy 24 units on the first baseline at 24. Both Ж glyphs use PT Serif on the second baseline at 50. Compare the frame to a control made by wrapping just ЖЖ in a span requesting PT Serif. Pixels and line positions agree. Successful fallback needs no missing-family warning. |
| Only PT Serif | Report the missing NCF Arithmetic family at the text. Render the copy as PT Serif. Save without edits and compare all source bytes. Restore the arithmetic face and reopen to recover the first result. |
| Only NCF Arithmetic | Preserve the two A glyphs. Show missing-glyph marks for the two unresolved Cyrillic clusters and identify their ranges. |
| Both faces supplied from a relocated project | Reopen under the same shaping environment and compare with the original two-face frame. Both lines and all pixels agree. |

To check the fixture faces independently, run these commands from the repository root. The 2000-unit scale expresses advances in hundredths of a scene unit at the caption’s size.

```sh
hb-shape --font-size=2000 ncf/conformance/attached-drawables/arithmetic.ttf 'AA ЖЖ'
hb-shape --font-size=2000 fixtures/fonts/PT_Serif/PTSerif-Regular.ttf 'ЖЖ'
```

The arithmetic face returns two boxes and a space at 1200 each, followed by two missing glyphs. PT Serif supplies both Cyrillic glyphs at 1894 each. The covered words therefore measure 24 and 37.88 scene units respectively and require separate lines at width 44.

The [preview pixel checks](../check_preview.py) compare fallback to the explicit span and probe the primary face’s ink. To reproduce with a closed font environment, run from the repository root:

```sh
ncf/target/debug/ncf-preview ncf/conformance/fonts/caption.nothing --fonts-only \
  --font 'NCF Arithmetic@400=ncf/conformance/attached-drawables/arithmetic.ttf' \
  --font 'PT Serif@400=fixtures/fonts/PT_Serif/PTSerif-Regular.ttf' -o /tmp/caption.svg
```

The [Nothing CLI regressions](../../../runtime/engine/tests/ncf_cutover.rs) render the same fixture, compare a combining accent against a whole-cluster span, save and reopen with the primary family missing, restore the binding, and physically move the project before comparing decoded RGBA.
