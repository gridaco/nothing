# Keeping libnothing in step with NCF

**M6A · 16 December 2026 · Engineering recommendation and working audit**
· [Upstream survey](../research/video-editor/authoring-parity/index.md)
· [Coverage ledger](../../../sdk/python/parity/coverage.txt)
· [Run the checks](../../../sdk/python/parity/README.md)
· [M6B results and generation decision](graphics.md#what-to-generate)
· [M6C timing and composition](timing-composition.md)
· [M6D rigging and morphing](rigging.md)
· [M6E independent use and recovery](usability.md)
· [M6F release profile](release-profile.md)

**Generate the inventory from the format. Design the Python calls around
the author. Test the saved result with an independent reader.** The
reference implementation for this decision is an audit of private build
`0.9.9.dev10`. No new authoring interface or public release is implied.

## What parity promises

An author should be able to express each supported, ratified NCF
operation through documented public calls, inspect the resulting
editable NCF and get an actionable error for an invalid request.
A third party should be able to build the same film tools on those
calls. Treat a missing writer as a gap even if only one production
currently needs it. Keep the [six design decisions](design.md#six-decisions-for-every-proposal)
for choosing the shape and the [independent use test](domains.md#separate-reuse-ownership-and-release)
for promoting a domain tool.

Coverage has a scope. Start with Level 1, report approved Level 2
extensions separately and keep trial syntax visible in its own
studies. Distinguish a reader limitation from missing Python access.
A picture assembled out of circles might resemble a brush. A recipient
must still be able to change the brush on the original stroke. The
editable relationship is the unit of success.

Authoring new files is one promise. Preserving somebody else's comments
and edits is [revision](rig-trial.md). Computing a deformed point at a
particular time is [evaluation](runtime.md). Accepting a version into a
film is a host decision. No percentage for authoring includes those jobs.

## A model for maintaining it

```text
NCF type model + vocabulary ──→ resolved owners, slots, fields and key types
                                             │
installed Python calls → ordinary NCF ────────┴→ structural diff for review
                              │
                              ├→ independent expectations for edits and errors
                              └→ native check → sampled conformance cases
```

| Authority | Keep here | Example |
| --- | --- | --- |
| NCF | Spelling, legal owners, defaults, units, key kinds, file meaning and conformance | A brush belongs to a stroke. Its type can change on a hold key. |
| SDK authoring | Python names, handles, omission, atomic construction, local errors and serialization | The stroke author can change its paint while preserving the brush and trim. |
| Native reader and evaluator | Whole-document validity, resources, clock resolution and sampled behavior | Two keys written in different units can land on the same instant. |
| Domain libraries | Convenient choices, sequences of operations, policy and taste | A calligraphy preset or a pose grid a studio may replace. |

Resolve inheritance, mixins, owner overrides and trial status once
through the [existing reference tool](../../../ncf/tools/reference/generate.mjs).
The adapter is checkout-only. The package stays usable without Node,
a project, a running editor or a native renderer. NCF's reference
pages and Python can consume the same model without parsing each
other's docs. Keep the native reader and physical expectations
independent of the Python writer.

### What to generate

**Now.** Generate a readable ledger directly from the resolved model
and public examples. Check it into the review so that a change from
`0..1` to `0..*`, or a changed inherited default, appears in the diff.
It is a result. No code reads it to decide what a user may write.

**When repetition warrants it.** If the next two families require the
same repetitive declarations, generate ordinary private Python source
for those facts at development time. Good candidates are allowed enum
values, property descriptors, primitive codecs and type hints. Check
generated output for freshness and ship it in the wheel. Keep source
and stubs together or derive both from the same declaration. Give a
descriptor its owning element, local name and key kind. Only the
writer should know the XML spelling.

**Keep explicit.** Author-facing signatures, grouping of arguments,
validation that depends on context, handle identity and mutation
behavior need deliberate design. A script should be able to pass a
stroke to a brush helper and keep editing the same underlying stroke.
Use a single representation of the authored state. Store omission
deliberately. An omitted corner inherits the sampled corner radius,
and copying today's value would break tomorrow's animation. Give generated
and handwritten code separate files and reject manual fixes inside
generated output.

The current reference module loads example metadata as well as the
resolver. A second code generator would justify factoring the resolver
into a format-owned module with a tested output contract. Until then the
[small adapter](../../../sdk/python/parity/model.mjs) contains that dependency.
A second WebIDL parser would create a second interpretation of NCF.

## Competing implementations

The [precedent study](../research/video-editor/authoring-parity/index.md)
compares Altair's chart and schema layers, OpenUSD's schema registry,
MLIR's validation phases and Buf's different compatibility questions.

| Model | What a new property costs | Decisive limitation or reason to switch |
| --- | --- | --- |
| Handwrite every builder and rely on examples | One new call or argument and its tests | An unrequested field can stay missing indefinitely. Current width and height illustrate this. |
| Generate a public class for every element | A mechanical field addition can be almost free | Layout decisions leak into call sites. A stroke has separate paint and trim children, and one scalar spacing parameter changes requiredness by mode. Good for a separate document tool if that exact tree is the desired product. |
| Resolve the schema dynamically at runtime | A new model can supply fields without rebuilding Python | Introspection, type checking, version negotiation and installation all have to agree. Revisit for applications loading third-party schemas at runtime. |
| Bind every operation to the native reader | One implementation can own complex semantic checks | Construction acquires a native installation and version constraint. Revisit a narrow binding if the same complex rule must be run interactively and batch validation is measurably inadequate. |
| **Resolved structural checks with explicit Python calls** | New format facts appear as reviewable gaps automatically. Python adds a route, a case and an outcome check. | Requires maintaining examples and reviewing the diff. Prefer generated private accessors if repeated manual definitions start drifting. |

A clean reinstall from an independently rebuilt wheel produced the same
ledger. The wheel and source archive matched their pre-audit bytes. This
measured the packaging cost of **the audit**. The relative maintenance
costs of future generated builders remain predictions.

## Attempts to break the model

### Can a generated constructor teach a brush?

A temporary Python dataclass projected the [brush fields](../../../ncf/docs/reference/brush.md)
into keyword-only arguments. It used requiredness and named values
from the resolved model. The two required arguments were `type` and
`href`. The same valid artwork and trim from [Refit](../../../ncf/conformance/brush-strokes/01-refit.nothing)
were used in all three cases.

| Written fields | Constructor and vocabulary | Native check |
| --- | --- | --- |
| Stretch and artwork | Accepted | Accepted |
| Scatter and artwork | Accepted | Rejected for missing spacing |
| Scatter, artwork and spacing 20 | Accepted | Accepted |

This also exposes why blanket code generation has costs. `seed` is
declared as a string with an unsigned integer grammar. `drive.from`
collides with a Python keyword. A parser can read the legal spellings,
while an API designer has to decide which values and words feel natural
in Python.

For a **static** brush a candidate could make spacing required in the
scatter signature. These are sketches for comparison only.

```python
ink.brush(stretch("taper.svg"))
ink.brush(scatter("taper.svg", spacing=20))
```

Before promoting those spellings, try changing the brush type at a held
key while the trim continues. A builder that fixes a mode forever loses
a legal [NCF edit](../../../ncf/spec/brush-strokes.md). A missing
spacing should name the stroke, the relevant frame if known and the
required positive spacing. An unsupported valid feature should identify
the SDK or reader limitation. Reject a bad local change before mutating
the draft. Check graph dependencies once the necessary context exists.

### Does the same conclusion hold on a rig?

In [Turn and blink](../../../ncf/conformance/shape-keys/24-turn-and-blink.nothing)
the turn already has a keyed weight. Adding a drive from blink while
keeping that track passed the spelling check. The native reader refused
two sources of the weight. A `drive` is a legal child. Its presence
changes the legality of a sibling. The format's
[corrective rule](../../../ncf/spec/correctives.md) belongs in the
native check even if Python can diagnose a local conflict earlier.
This is independent of the brush's mode-dependent argument.

### What actually failed in a disposable checkout?

| Change made in isolation | First useful signal |
| --- | --- |
| Rewrite a translation's descriptive sentence | No change in the structural ledger, as intended. |
| Change the group blend fallback, remove cap keyability or allow repeated brushes | All three kept the same 370 vocabulary entries. The resolved ledger identified the exact default, target or cardinality change. |
| Add a brush enum member in WebIDL alone | The existing vocabulary comparison failed before the ledger was emitted. |
| Remove the only width track from the public example | The ledger lost both `rect/animate` and `rect.width` as a track. |
| Switch that track to height in the saved file | Both forms passed Nothing. The tags and attribute names remained identical. Only the property target changed. The SDK exposes a width handle today. |
| Remove a 16-frame matte offset | The structural report stayed identical. The consumer expected an in-point of 2/3 s and rejected the change. |
| Remove the first of two required stroke widths | Another stroke still supplied that field. The ledger stayed identical and the native reader rejected the broken occurrence. |
| Replace a later key with time zero after frame zero | The native reader rejected a duplicate instant. |

A second control with [Airmail](../../../sdk/python/examples/stamps.py)
also kept its 15 element names, 42 owner/attribute pairs and 20 child
pairs after losing the offset. The [existing consumer test](../../../sdk/python/examples/test_recipes.py)
checks the source clocks. Keep such expectations even when generated
evidence reaches every row.

## Review and release

The [structural report](../../../sdk/python/parity/coverage.txt) measures
**observations**, including automatic output. It cannot prove that
an author can set every value. Changing a field from an implicit
constant to a real control can leave the count unchanged. A new
operation needs an independent test for the saved value, revision and
refusal. For a sampled promise, include the decisive frames and a
cold seek. For a new named value or level, verify reader behavior
against a format-owned case. Changes to prose, assets or evaluation
can require this review even when no structural row moves.

Compare four results before increasing a support claim.

1. A fresh author can find the operation in the installed guide,
   signature or help and correct a wrong call from its diagnostic.
2. A public call writes the intended role, fields and units. A revision
   affects only the intended owner and an invalid edit is recoverable.
3. An existing reader accepts the delivered files. The expected edit
   survives reopening. A supported sampled operation agrees with its
   conformance cases.
4. Existing scripts and existing files still meet the promised
   [compatibility policy](compatibility.md), or a reviewed migration
   identifies the break and recovery path.

A format revision can land with an acknowledged Python gap during alpha.
A release claiming complete coverage for that profile cannot leave such
a gap. The first high-value authoring comparison is keying the height of
a rectangle beside its width, followed by fitting artwork to a stroke
and changing a rig control. Those exercise repetition, conditional
arguments and references respectively.
