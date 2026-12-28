# What can I ask before placing a drawing?

**17 December 2026 · Internal trial · libnothing 0.9.9.dev19**

A director can ask a character which gestures it offers as soon as the
drawing arrives. A designer choosing the size of a label needs one more
fact. Which film will open it? The two questions made different demands
on the [authoring contract](shared-sdk.md#which-document-is-being-inspected).

## Will the label fit?

The [PIP! retail label](pip.md#what-broke) uses **Double Cherry** at
42 units and weight 900. Compare a request made before adding the text
with the local width reported by the editor after placement. The two
delivered cuts show the same source instant at master frame 174 and
display frame 18. Both use the supplied face.

| Entry and requested family | Before placement | Placed width |
| --- | ---: | ---: |
| Retail master and portrait display, Pip Sans | 301.938 | 301.938 |
| Arial bound to Aileron Black | 301.938 | 301.938 |
| Arial bound to Grid Sans | 291.270 | 291.270 |
| Arial from the system | 289.386 | 289.386 |
| Aileron Black with a final space | 309.330 | 309.330 |

Widths are in local scene units, rounded to three decimals. Both cuts
and all nine [one-line controls](film-toolkit.md#the-printed-label)
agreed within 0.001. In the illustrative 296-unit space, a check
against installed Arial would approve a label that overflows in the
Aileron cut. The trailing space changed the advance by 7.392 without
changing a pixel at a fixed left origin.

Moving both edits preserved the measurements. Removing a bound face or
asking for an unlisted family in a bound edit failed even with Arial
installed. Replacing the face at the same path changed the next answer.
The first measurement retained its original value.

An editor query after placement remains sufficient for local bounds.
For independent letters we also compared glyph identifiers, scales and
baseline positions from the painter for the whole line and its separate
pieces. Both label faces agreed, as did the kerning, ligature and
combining accent controls. A contextual substitution that changed the
isolated drawing was refused. Separate paints may still blend differently.

Use the [film entry for measurement](../../../sdk/python/README.md#move-the-letters-experimental),
including when a label lives in a linked file. The
[native query](../../cli/README.md#measure-one-line-experimental) needs
an existing entry and its fonts. It can run with other media offline.
It covers one plain Latin line. Checking whether a glove obscures the
label still requires the picture.

## What can this bird do?

The [received bird](../../../ncf/docs/media/bird-pair/bird-hop.nothing)
declares one action, **hop**, and a parameter, **blink**, with a range
of 0 to 1 and a base of 0. The drawing runs at 24 fps. The
[parent film](../../../ncf/docs/media/bird-pair/source.nothing) declares
neither control. Listing dependencies identifies files but cannot say
which inputs their artist has exposed.

The [installed example](../../../sdk/python/README.md#discover-a-drawings-controls-experimental)
places the drawing twice for 48 frames. Leave the left bird alone.
Start both hops on the right six source frames later and close its
eye at frame 8. Compare three edits made from the same file.

| Comparison | Result on macOS with Metal |
| --- | --- |
| Two unchanged copies | Both halves matched throughout. |
| Delay alone | Every right-hand frame from 6 through 47 matched the original six frames earlier. |
| Add the blink | Only the right side changed, at frames 1–11. Repeated requests for frames 8 and 0 matched earlier visits. |

The source retained its bytes. Looking up an unknown parameter failed
before an edit. Supplying a misspelling directly on a file reference
survived serialization and failed native checking. Removing that exact
assignment restored the earlier drawing byte for byte. A frozen source
and its saved copy gave the same controls. Revising the file left the
earlier answer intact.

Checking every bounded morph would offer an unusable control. In the
[coupled spring](../../../ncf/conformance/physics/05-coupled.nothing),
the author can set **left** and **right**. The bounds on **swing**
limit a computed output. The spring owns its motion. Likewise a base
weight describes rest, while a key may supply a different first pose.

In a separate local check, 28 of 421 source files under NCF and Nothing
exposed controls. The native reader accepted all 58 reported parameters
at their base values and all eight actions with a one-frame delay.
It rejected 203 other morphs as inputs. One deliberately invalid
document failed earlier. These observations cover the sampled files.
A declaration list assumes a valid drawing and cannot certify it.

## Six decisions

| Question | Label · [D25](domain-ledger.md#d25) | Bird · [D50](domain-ledger.md#d50) |
| --- | --- | --- |
| Without it | Place a temporary line to get bounds. Bounds omit safe cluster starts. | Read markup and trace every writer. A simple range filter offers spring outputs. |
| Ship it? | Trial the entry option. Revisit if a supported line disagrees with the painter. | Trial a declaration snapshot. Revisit on a mismatch with native input eligibility. |
| Owner | The evaluator resolves faces and shapes the line. | The SDK reads declarations. The native reader validates the complete edit. |
| Name | Entry identifies the edit whose fonts apply. | Controls groups parameter ranges and action names. Keep action and parameter names separate even when they coincide. |
| Ergonomics | Keep the isolated call. Supply the entry only for project context. | Use the same lookup on a file or frozen drawing. One independent coding agent found both through installed help. A practicing artist has yet to try it. |
| Neighbours | Preserve existing placement and drawing calls. No general evaluator or cache required. | Share eligibility with frozen shots. File references can still precede their files. Preserve existing placement direction and defer live editing. |

These are internal trials. The label reuses PIP! and the bird is a
small control. Neither supplies the independent artist handoff for
[M8](milestones.md#next-decisions).
