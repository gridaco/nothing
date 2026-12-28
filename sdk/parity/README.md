# Authoring parity

The [capability matrix](capabilities.md) defines each writer's scope,
shared revision requirements and the limits of native evidence.
The [semantic audit](semantics.md) records the selected edits, picture
controls and gaps for each family.

From the repository root, use a fresh Python 3.11+ environment and Node 24+.
Install the wheel built from this checkout or install the Python package
directly with the first command.

```sh
python -m pip install ./sdk/python
npm --prefix sdk/js ci
npm --prefix sdk/js test
python -IB sdk/parity/check.py -v
```

This keeps four small cases from the [authoring review](../../runtime/wg/sdk-harness/authoring-review.md)
executable through the public Python and JavaScript imports.

- **Bird pair.** Direct only the right link, save a blink key 10⁻³⁰ seconds
  past half a second, reject duplicate keys and release each override.
  The link stays unresolved so the writers must preserve both time units.
- **Two hops.** Read an unfinished group's exact clock. Reuse the key
  list with a bad final time. Identify that key before suggesting a second
  track and preserve the first animation. Refuse to edit an
  action through the property or use its track as a target. Change both
  peaks through the saved track and move only the second play.
- **[Station](../../runtime/wg/sdk-harness/placement-time.md#one-use-at-a-time).** Crop,
  move and slip the first use. Refuse a bad replacement and retry. Protect
  the return on both a link and a checked shot. Cut a link between frames
  and check the exact excluded end.
- **Parade.** Fit two passes of a wave and both fades into 16 frames.
  Place the same shot in 15 seats across three windows. For each of the
  45 placements, revise its delay and a retained key, then restore the edit.

The check compares XML structure across writers and verifies the intended
changes independently. Each writer must preserve its own bytes after refusal
and restore them after undo. The cases need no private artwork, renderer or
native CLI. Native playback and pixel comparisons are separate checks.

## Verify a manual example

Run `node sdk/tools/docs.mjs check` from the root to install both packages
and exercise the programs readers download. The [shared runner](verify_example.py)
checks each take against independently authored observations.

| Writer | Edits with portable and native controls |
| --- | --- |
| Python and TypeScript | Shorten [one move](first_cut.py), direct [one bird](bird_pair.py), retime [one play](two_hops.py) and recut [one arrival](station.py). |
| Python | Revise [a wink](peach.py), [brush spacing](lullaby.py), [a rigged landing](visit.py), [a text cue](sent.py) and [two uses of one source](handoff.py). |

Follow the
[contributor workflow](../tools/README.md#reuse-a-check) to reuse a check
or add an observation. [API coverage](../tools/README.md#review-api-coverage)
tracks declaration and help changes separately from these behavior checks.

## Check the capability matrix

After the setup above, install the NCF reference tool's locked dependency
and run the audit from the root.

```sh
npm ci --ignore-scripts --prefix ncf/tools/reference
python -IB -m unittest discover -s sdk/parity
python -IB sdk/parity/matrix.py
python -IB sdk/parity/matrix.py --rows
```

The [portable workflow](../../.github/workflows/check-libnothing-parity.yml)
checks the [Python inventory](../python/parity/README.md), type-checks the
[TypeScript consumer](../js/test/profile.ts) and runs both writers. The
audit uses the same resolved NCF rules and observation code for both.
It compares exact addresses against the reviewed targets in
[capabilities.md](capabilities.md). It also checks family assignments and
the counts derived from those targets. A review must explain any addition,
loss or narrowing. Keep the declaration, JS runtime and paired tests
alongside the structural checks.

The TSV output lists one row per resolved operation. For example,
`rect.height` has separate field, track and morph rows. Only the field
has a TypeScript witness today. Each file name belongs to its own
writer's delivery. An excluded trial field earns no credit on either side.

To include reader acceptance, follow the [native setup](../README.md#build-the-native-runtime-for-sdk-checks)
in this checkout. The
[macOS workflow](../../.github/workflows/runtime-ci.yml) runs this check with its debug CLI.

```sh
python -IB sdk/parity/matrix.py --nothing "$NOTHING_BIN" --rows
```

The audit materializes each writer's files in a separate temporary
directory and runs `nothing check` on every drawing. A single failure stops the
report. Without `--nothing` the reader column stays `unchecked`. An `opened`
row means Nothing accepted every example listed there. Consult the
[native evidence](capabilities.md#authoring-and-native-evidence) for
actual samples, mixes and playback. Run the [development harness](../python/harness/README.md)
and [picture comparisons](../python/parity/README.md) separately.

## Check semantic edits

Use the same installed wheel, reference dependency and compiled JS package
as above. Run the Python type check in that environment and the strict TS
check through `npm test`. The portable discovery command also checks that
the [review](semantics.md#family-results) still covers the matrix and tests.

```sh
python -m pip install mypy==1.18.2
python -m mypy --strict sdk/parity/semantic_case.py sdk/parity/test_direction.py \
  sdk/parity/test_films.py sdk/parity/test_ink.py sdk/parity/test_rigs.py sdk/parity/test_scenes.py \
  sdk/parity/test_shaders.py
npm test --prefix sdk/js
python -IB -m unittest discover -s sdk/parity
```

The [paired film tests](test_films.py) run the [TypeScript takes](../js/test/films.ts)
beside Python. Station compares a ticket riding the train with one pinned
to the map. Lucky Cats synchronizes only the middle wave across 15 seats.
Both cases use simple shapes and require no production files.

The [paired shader test](test_shaders.py) runs its [TypeScript half](../js/test/shaders.ts)
in the same way. Both repaint a group, a linked drawing, a checked shot and
the whole picture with the same WGSL files. One table of paths, names and
values goes through both writers, and each must refuse the same ones. It
also compares the list of words that WGSL reserves with the
[format's own](../../ncf/shared/shader.rs).

With the release CLI built above, first check native admission and diagnostics. On a
Metal host enable the additional picture comparisons. The latter command
includes admission. Each run stages files in temporary directories.

```sh
NOTHING_BIN="$PWD/runtime/target/release/nothing" python -IB -m unittest discover -s sdk/parity
NOTHING_BIN="$PWD/runtime/target/release/nothing" SDK_PICTURES=1 python -IB -m unittest discover -s sdk/parity
```

The test count stays the same. Without the environment flags a pass covers
only portable checks. With pictures, compare against explicitly retimed,
static or separately authored controls using the [strict batch reader](../python/harness/playback.py).
The [dev31 regressions](semantics.md#regression-results) require cross-unit play
edits to type-check and literal tabs to survive in TS text and spans.
Run the [native checks](../../runtime/docs/tests.md) separately for gradient
painters, clip coverage, PCM gain and seeking through a cut.
