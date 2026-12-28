# Checking NCF authoring coverage

[Current ledger](coverage.txt) · [Release profile](../../../runtime/wg/sdk-harness/release-profile.md) · [Engineering decision](../../../runtime/wg/sdk-harness/parity.md) · [NCF model](../../../ncf/spec/type-model.md)

The [shared capability matrix](../../parity/capabilities.md) uses this
same inventory for both writers. Its [expanded rows](../../parity/README.md#check-the-capability-matrix)
identify which examples emitted a particular structure.

The ledger is a diff between reviews. It shows what the format permits
and which structures the [edit](examples.py), [graphics](graphics.py),
[motion](motion.py) and [rig](rig.py) examples actually emit.
An entry with `+` appeared at least once. An entry with `-` still needs
an example. A missing example can mean a missing feature or a gap in
these probes. No count here certifies author control or playback.
The [playback comparison](../../../runtime/wg/sdk-harness/authoring-playback.md)
follows individual revisions from Python to strict pictures and sound.
Repeat selected cases in the [development harness](../harness/README.md).
The final `~ trial` section lists excluded syntax, including trial
fields on otherwise supported elements. These rows earn no credit.

## Run from the runtime workspace

Use Python 3.11 or later and Node 24. Install the reference tool's locked
dependency once. Use a fresh environment so that the reader sees the same
version as a consumer. Reinstall the package after changing its sources.

```sh
npm ci --ignore-scripts --prefix ../ncf/tools/reference
python3.13 -m venv .local/parity
source .local/parity/bin/activate
python -m pip install --no-deps ../sdk/python
python -IB -m unittest discover -s ../sdk/python/parity
```

This checks the installed package. The last command prints a unified
diff on drift. To include native validation, follow the
[native setup](../../README.md#build-the-native-runtime-for-sdk-checks) at the repository
root, then return to `runtime/` in the same shell.

```sh
NOTHING_BIN="$PWD/target/release/nothing" python -IB -m unittest discover -s ../sdk/python/parity -v
```

With `NOTHING_BIN` set, the full suite needs Metal. To use just the reader,
append `-k Handoff`. To include the [delivery tests](test_delivery.py),
append `-k Handoff -k Delivery` with a CLI supporting `inspect --check-inputs`.
These tests relocate edits, check nested crops and reject incomplete
deliveries and missing fonts. The [two-face label check](test_delivery.py)
uses the [repository fonts](../../../runtime/fixtures/fonts/README.md). Keep it here
so the native examples in the source archive need no checkout.
[Picture comparisons](test_pictures.py) rebuild
selected [format cases](../../../ncf/conformance/README.md) from public
Python calls, copy only the necessary artwork into a fresh folder and
compare strict renders at the same frames. The diamond cases in
[graphics.py](graphics.py) and [rig.py](rig.py) exercise writing and
reading only. The [paint harness](../harness/graphics_limits.py) compares
a keyed diamond with a static reference on Nothing. The standalone previewer
still diagnoses that sample.
The [motion review](../../../runtime/wg/sdk-harness/timing-composition.md) covers
separate clocks, mask modes, attached pictures and text inheritance.
The [rigging review](../../../runtime/wg/sdk-harness/rigging.md) covers targets,
rest poses, solved joints, painted meshes, springs and saved performances.
The [independent retakes](../../../runtime/wg/sdk-harness/usability.md) check
discovery and recovery separately from structural coverage.
The [audio handoff](test_audio.py) changes gain, the sample boundary
and the resource independently. The [route handoff](test_locator.py)
exercises a held change of geometry. The picture tests move its marker
one frame early to exercise a sample failure. They also compare one
inherited drawing across two viewports with independent controls.
The [project checks](test_timeline.py) open the timeline and compare
Nothing's placement windows and marker occurrences. A strict render of a
flash between two scene frames checks fractional mapping independently.
These cases use the [timeline contract](../../../timeline/spec/README.md)
and carry no NCF structural coverage credit.

The [portable workflow](../../../.github/workflows/check-libnothing-parity.yml)
runs the package and structural tests on Python 3.11 and 3.12. The
[macOS job](../../../.github/workflows/runtime-ci.yml)
runs the handoff and delivery cases against the checkout and native
reader. On Metal it installs the built wheel, runs the native examples
from the extracted source archive and checks pictures against the
repository fixtures. Neither the audit nor Node ships in the Python package.

## Keep type hints and runtime choices together

[choices.py](choices.py) reads the resolved fields used for Python
`Literal` aliases. The site list names the owner and attribute. Several
sites can share one alias only while their choices agree. For instance,
groups support pass-through and sequence placements do not. A reader of
the wheel gets [ordinary Python types](../src/nothing/_choices.py) and
the validators use the same values. A bool such as shadow inset still
has its own Python conversion.

After a deliberate change to a choice, inspect the preview and review
the validator, type annotation, conditional rules and old files. Run
these commands before refreshing the ledger. The first two work without
an installed SDK.

```sh
python -B ../sdk/python/parity/choices.py
python -B ../sdk/python/parity/choices.py --write
python -m pip install --no-deps --force-reinstall ../sdk/python
```

The portable tests compare the generated source, inspect public method
annotations from the installed package and require an example for
each resolved element, child relationship, field, named choice, track
and morph operation. [The test](test_parity.py) compares both sets
directly, with no deferred owners or hardcoded total. Removing just the
height target from the resize study loses `morph rect.height` even
though a height track is still present. Regenerating the ledger alone
cannot bless a missing example.

Check grammar alternatives separately. For instance, `performance.inputs`
can store an action delay, one parameter value or a series of timed
values. An example of any one satisfies the field row. The
[performance tests](../tests/test_performance.py) distinguish them.

## Review a change

1. Read the failing diff before regenerating. A change from `+` to `-`
   lost a witness. A new `-` can be a newly ratified field that Python
   cannot write yet. Name the gap and its owner in the review. Check for
   effects on existing files and scripts, especially omitted defaults.
2. For new support, add a focused public call in [examples.py](examples.py).
   Check what was saved, one consequential revision and a failure with
   recovery in a separate consumer test. For a new feature family, give
   it a separate example function and include its returned files.
   Use the [format cases](../../../ncf/conformance/README.md) for expected
   behavior. Keep raw XML and private members out of the authoring step.
3. Check the profile. The [format adapter](model.mjs) resolves the
   inventory with and without trial entries after inheritance. Review
   any move between the two sections, even if all examples still pass.
   The ten Level 2 fields of strokes and brushes, two additional brush
   types and the provisional shader are marked in [report.py](report.py)
   because the [level decision](../../../ncf/spec/README.md#level-2)
   is in prose. Their child choices and keyability follow the field.
   Other nontrial entries default to Level 1. Remove the exception list
   when the format provides equivalent annotations.
4. Run `python -B ../sdk/python/parity/report.py` for a preview. For a
   deliberate update, run the commands below. Include the generated
   file with its inputs. The generator never runs during installation.

```sh
python -B ../sdk/python/parity/report.py --write
git diff -- ../sdk/python/parity/coverage.txt
python -IB -m unittest discover -s ../sdk/python/parity
```

## Read a row

| Kind | Meaning |
| --- | --- |
| element | A concrete XML element occurred. |
| child | That owner contained that child. The count restriction applies to the whole slot, including any alternatives listed after `among`. |
| field | An attribute was written on that owner, possibly automatically. For instance, a masked stack always writes a normal group blend. |
| choice | A named value occurred on the base or in one of its keys. |
| track | The named property was targeted on this owner. Text and span copy can be targets without a base attribute. |
| morph | A target set this property on its parent. Eligibility follows the [continuous property rule](../../../ncf/spec/type-model.md#morph-targets). |

Each row represents a distinct question. The audit compares resolved
defaults, requiredness, types, units, grammar labels, key kinds and child
alternatives. It refuses observations outside that structural inventory.
It does not interpret prose restrictions or check every occurrence.
Paint order, resource contents, mixed clocks, active rig context, sampled
ranges, PNG brush ink and closing a lap need independent cases. A legal
source can still give the wrong picture at a particular frame.
