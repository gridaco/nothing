# Agent readiness

| Task                                | Evidence in this draft                                                                                                                                                                                                  |
| ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Author a scene from a compact guide | The [guide](llms.txt) covers the document, graphics, property tracks and sequences. The [generated vocabulary](docs/vocabulary.md) lists spellings by owner.                                                            |
| Find a property to patch            | The [fixed-viewport rectangle](conformance/rectangle.md) identifies the exact source bytes for a width edit. The [gradient and stroke cases](conformance/README.md) identify a key and expected samples after its edit. |
| Check example spellings             | Run `python3 n0-format/tools/vocabulary.py --check` from the repository root. It checks example vocabulary and table freshness.                                                                                         |
| Check expected meaning              | The [graphics and timing cases](conformance/README.md) and [SVG exchange pair](conformance/rectangle.md) supply acceptance criteria.                                                                                    |

Run `python3 n0-format/conformance/check_composition.py` to check both XML
files in the [moving-card case](conformance/composition-card.md), including
the independent source slip and held copy edit. The script samples the
fixture's values and checks the expected arithmetic.

The [preview CLI](tools/n0a-preview/README.md) renders the moving card,
rectangle and subtraction case to standalone SVG. The [pixel probes](conformance/check_preview.py)
exercise edits through the actual command and an external SVG rasterizer.
The cubic trim probe checks the endpoint at half the contour length and
the change in coverage when an author switches from a butt cap to a round cap.
The closed-rail probe checks the join where a translucent band crosses the
seam and the butt caps at its two tips.
Editor save/reopen, full canonical-specimen rendering, and round-trip SVG
conversion still need implementation evidence.
