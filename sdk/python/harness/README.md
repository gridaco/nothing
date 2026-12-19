# libnothing development harness

Run a small set of consumer edits against an **installed wheel**. Check
the original result, a second edit, the damage a rejected edit could
cause and a successful retry. [Package tests](../tests/) cover individual
operations. [Parity checks](../parity/README.md) cover the format.
[Design reviews](../../../runtime/wg/sdk-harness/README.md) explain the decisions.

<a id="run-from-n4"></a>

## Run from the runtime workspace

With Python 3.11+ and a private wheel installed, the default needs only
Python. Reinstall after changing the SDK. The runner prints the version.

```sh
python -IB ../sdk/python/harness/check.py
```

For a new environment with the current checkout, run these commands first.

```sh
python3.13 -m venv .local/consumer
source .local/consumer/bin/activate
python -m pip install --no-deps ../sdk/python
```

| Selection | What a regression would break |
| --- | --- |
| Default · [API review index](surface.md) | Spot missing or repeated decisions when a wheel adds, moves or drops a name on any surveyed receiver. Update the index and the relevant behavior case together. |
| Default · [Station](../experiments/station_recut/test_cut.py) | Compare a move with a head crop, recut twice, protect the hold, notice stale chapters and recover from a collision. |
| Default · [Station return](test_windows.py) | Crop and move one use, slip its source, recover from a refused edit, extend the selection and move again. Keep the other use, the source marker and the parent fade. |
| Default · [Outside take](../experiments/producer_handoff/test_handoff.py) | Reject a missing or duplicate picture, distinguish picture coverage from exact time and preserve callback order. |
| Default · [Last train](test_composition.py) | Build a timed word and two openings with [documented calls](last_train.py). Catch a fade collision at 12 fps and a meter collision at 16 fps before inserting either child. Retry on the unfinished scene and edit the new track. |
| Default · [Station announcement](test_composition.py) | Refuse an iterator without reading either input, then preserve both breaks through a missing word and a corrected transcript. Stream the exposures, change one of two identical holds, recover a missed deadline and resume after a head trim and alert. |
| Default · [Recording light](test_handles.py) | Revise both peaks and delay only the second hop. Retry a pending mask and edit its mode after a competing builder fails. |
| Default · [Route inputs](test_route.py) | Keep the last vertex attachment after a bad detour. Reuse one set of points for drawing and measurement. Preserve repeated requests and reject an invalid batch before sampling. |
| Default · [Closing route](test_contour_edits.py) | Install and revise the same late trim key on two paths with identical holds and different bases. Recover from a refusal on the same handle. |
| Default · [Return trip](test_received.py) | Isolate the second direct row on a copy. Detect stale source and index bytes, a new reader of the proposed copy and an occupied destination. |
| Default · [Repair evidence](../experiments/rig/test_repair.py) | Recover a missing grid part and a reviewed coordinate from known evidence. Preserve a later route or timing change. Refuse new conflicts. |
| `--motion` · [Swing pair](../experiments/swing_pair/verify.py) | Check both occurrences against fresh readings after a backward seek or a change before the cut. Keep [old readers and different performances](../experiments/swing_pair/tests.rs) separate at the same instant. |
| `--pictures` · [Caption pictures](pictures.py) | Compare the opening, interruption and fade retake with an independently calculated picture at every frame and after repeated seeks. |
| `--pictures` · [Shared highlight](pictures.py) | Revise the original hold while a second author keeps the flash, interruption and fade editable. Adding a third hold covers the flash when both start together. |
| `--pictures` · [Recording light](pictures.py) | Compare one hold in the scene with a hold in each play. Check the retake, both peaks and backward seeks against fixed positions. |
| `--pictures` · [Route detours](pictures.py) | Check the return trip and two revisions against independent positions. Submit an ordered frame wrapper with repeats and backward seeks. |
| `--pictures` · [Retail label](measurement_pictures.py) | Restore a missing bound face and revise just the last copy key. Replace font bytes at the same path and catch stale word pivots even at equal advance. Uses [two local CC0 fonts](../../../runtime/fixtures/fonts/README.md). |
| `--pictures` · [Measured words](measurement_pictures.py) | Retry outside a warp, switch both words at the peak of a lift and compare with single layouts after seeking. Compare an empty polyline's origin with direct placement and a refused empty path. |
| `--pictures` · [Dock visits](pictures.py) | Recover from zero travel. Compare the stripe and traveler against known distances and keyed vertices through a pause, a return and two reroutes. |
| `--pictures` · [Delivery](delivery_pictures.py) | Keep a cover through two failed attempts, change one cut's font and detect a linked directory. Recheck a move after the sender exits and recover from a new manifest. Distinguish a clipped definition from an artwork dependency with identical inputs and rows. Compare a gap with a shorter take that looks complete. |
| `--pictures` · [Protected cuts](delivery_pictures.py) | Revise the master and refresh a trimmed preview while preserving a booked spot. A replacement at the shared path passes receipt verification and changes the spot. Check every frame after reopening both versions. |
| `--pictures` · [Loop restart](delivery_pictures.py) | Compare two child placements with rows copied from two excerpts. A wrong in-point repeats a frame despite a valid receipt. Repair the join and slip the overlay in both cuts. The pictures agree while the source cue moves and the copied ruler cue stays put. |
| `--pictures` · [Received artwork](received_pictures.py) | Add a camera before cutting to it. Move and resize a saved button, direct one blink, separate a return in a reused cut and reject a stale repair even on a no-op. |
| `--pictures` · [Native admission](../parity/test_audio.py) | Add sound to a child under an animated parent, keep its sibling editable and revise one sample's gain after a refused negative value. |
| `--pictures` · [Time boundaries](../parity/test_pictures.py) | Put a marker one frame ahead of its new vertex, then recover. Check the last picture when a disabled row ends later. |
| `--pictures` and `--preview` · [Glass](glass.py) | Keep a moving stripe frosted inside the window. Check two clip placements, isolation and a local mask. [Join and separate two panes](../../../runtime/wg/sdk-harness/foundation.md#when-two-windows-touch) and identify the previewer's stroke limit. |
| `--pictures` and `--preview` · [Half frame](test_windows.py) | Crop a 24 fps lamp to 18½ frames. A 48 fps parent must show the difference from rounding up on frame 49, including a backward seek. |
| `--pictures` and `--preview` · [Paint](graphics_limits.py) | Switch the right tile to a diamond or an aligned compound stroke. Preserve the left move. Verify the previewer's diagnostic separately. Move and recolor a ninth stop. |
| `--pictures` and `--preview` · [Contour comparisons](test_contour_edits.py) | Separate a future trim key from an invalid active value. Seek through the [two-path workaround](../../../runtime/wg/sdk-harness/api-review.md#when-the-contour-closes). Compare the inner edge of a compound path with fixed bands as a hole opens. |
| `--pictures` and `--preview` · [Brush switch](graphics_limits.py) | Turn a taper into separate marks, catch a one-frame conflict, correct the switch and reverse just the taper. |

Each option adds to the default set. The [Rust comparison](../experiments/swing_pair/README.md)
builds a private CPU probe using Cargo. For the [strict picture checks](../RENDER.md),
follow the [native setup](../../README.md#build-the-native-runtime-for-sdk-checks) at the
repository root, then return to `runtime/`. The pictures need Avenir Next.
The [standalone preview](graphics_preview.py)
can run separately. Each reader gets its own reference pictures. An explicitly requested
check must run. Missing suites, empty selections and skips fail the run.

Two contour rules are still open. At an open frame, a future key past
the seam can produce either a specific diagnostic or the open control
picture. An active value past the open end must fail. For compound paths,
the bands describe Nothing's current handling of the fill rule. The previewer
may report its alignment limit or match those bands. Revisit the controls
when NCF settles [trim coverage](../../../ncf/spec/contour-trim.md#coverage)
and [stroke alignment](../../../ncf/spec/graphics.md#paint).

```sh
python -IB ../sdk/python/harness/check.py --motion
NOTHING_BIN="$PWD/target/release/nothing" python -IB ../sdk/python/harness/check.py --pictures
(cd ../ncf && cargo build --locked --release -p ncf-preview)
NCF_PREVIEW_BIN="$PWD/../ncf/target/release/ncf-preview" python -IB ../sdk/python/harness/check.py --preview
```

The [portable workflow](../../../.github/workflows/check-libnothing-parity.yml)
runs the default cases. The [Nothing workflow](../../../.github/workflows/n4-ci.yml)
adds the pictures on Metal. Run the numeric option locally when changing
evaluation and the preview option when comparing readers. Combine the
flags to run all three. These cases need no Blender install, supplied
footage or instrumented engine.

The [live edit checks](../../../runtime/wg/sdk-harness/authoring-handles.md#verification)
exercise explicit track selection, stale mask handles and a borrowed
group's clock. Run the [paired cases](../../parity/README.md) to check
both writers against the same edits. The
[placement cases](../../../runtime/wg/sdk-harness/placement-time.md#one-use-at-a-time)
keep the first handle through a crop, move, slip, refusal and replacement.
Compare each result with a fresh cut. For [measurement](../../../runtime/wg/sdk-harness/measurement.md#the-second-spelling),
the [writer tests](../tests/test_typography.py) also check the bytes
after two refusals and an edit through the retained track. Empty groups
can escape a picture comparison.

The [library review](../../../runtime/wg/sdk-harness/library-helpers.md#two-cuts-of-one-announcement)
keeps the group and span returns. Compare [retained tracks](../README.md#share-a-highlight-and-a-fade)
with an extra hold at the same start. Compare a temporary interruption
with two explicit openings and the frame-by-frame opacity reference.
The [word](../tests/test_timing_recipes.py) and [exposure](../tests/test_exposure.py)
tests check how far validation reads before a refusal.

For [discovery and signature changes](../../../runtime/wg/sdk-harness/discovery-inputs.md),
run the survey against the installed wheel. With mypy available, check
the same route as a typed caller. The comparison used mypy 1.18.2 on
CPython 3.13. The default harness has no type checker dependency.

```sh
python -IB ../sdk/python/experiments/inspect_surface.py
mypy --strict ../sdk/python/src/nothing
mypy --strict --python-executable "$(command -v python)" ../sdk/python/harness/test_route.py
```

The first type check covers the checkout. Run the second separately
against the installed package. Strict checking flags stale suppressions
on deliberately invalid edits. [The route caller](test_route.py) also
passes a statically valid `UserList` to the writer and checks its refusal.
Compare [runtime inputs](../../../runtime/wg/sdk-harness/discovery-inputs.md#three-collection-contracts)
with [the producer regressions](../tests/test_batches.py) for partial
iterators, changed counts and repair on the original handles.

Read the [playback results](../../../runtime/wg/sdk-harness/authoring-playback.md)
before changing an expected refusal. If a reader gains support, replace the
refusal with an independent picture or mix comparison. Strict Nothing requests
run in separate processes, including the [nine-stop regression](../../../runtime/wg/sdk-harness/authoring-playback.md#the-nine-stop-ramp).
The [native control](../../../runtime/engine/tests/ncf_cutover.rs) checks RGBA
at explicit stops and across a translucent interval on both painters.

The [received artwork comparison](../../../runtime/wg/sdk-harness/received-artwork.md)
also exercises the private mesh solver. The wheel excludes it. The
Nothing workflow runs [its checks](../experiments/rig/test_mesh.py) separately
on macOS with the checkout package. To repeat the full rig suite, including
Wren and the pose grid, run this command from `runtime/` with the native CLI built.

```sh
PYTHONPATH=../sdk/python NOTHING_BIN="$PWD/target/release/nothing" python -B -m unittest discover -s ../sdk/python/experiments/rig
```

The [delivery review](../../../runtime/wg/sdk-harness/delivery-review.md)
records the retry repair and the independent recipient checks. Keep the
[local Blender replay and cold seek](../experiments/producer_handoff/README.md#reproduce)
separate from the small cards above. Use the matching installed wheel.
The [operator replay](../experiments/replacement/README.md#watch-the-change)
also exercises late completion and cancellation.

## What earns a place

1. Start from a real consumer decision that would change under two
   plausible designs. Name the edit, what must stay fixed and the first
   useful recovery. Follow the [outside author review](../../../runtime/wg/sdk-harness/library-composition.md#repeat-the-handoff)
   separately when testing discovery.
2. Keep the smallest repeatable case with an independent expected result.
   An outside implementation uses the documented surface. Only its
   comparison test may call the helper being recreated.
   Compare the live draft as well as the old snapshot. For a timing
   boundary, include its neighbours and a return seek when relevant.
   A broken workaround is evidence. Avoid requiring it to stay broken.
3. Reuse a test at its owner when possible. Register only its needed
   module in [check.py](check.py). Keep the default dependency-free
   beyond the wheel. Give native work an explicit selection. Check the
   workflow's input paths if adding a dependency outside `../sdk/python/`.
4. Link the result to the [decision ledger](../../../runtime/wg/sdk-harness/domain-ledger.md).
   If a stronger test already covers the same failure, point to it.
   Retain the decision and its scope when replacing a check.

The harness lives in the checkout, outside both distribution archives.
Keep full productions, alternative drafts, private prompts, working
captures and generated media in local study folders or external projects.
A passing run verifies the selected behaviors. Independent discovery,
artist judgment and adoption still need their own evidence.
