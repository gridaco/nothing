# Can someone else make the retake?

**M6E · Internal alpha · 16 December 2026 · `0.9.9.dev14`**

[Try the three films](../../../sdk/python/examples/README.md#make-a-retake) ·
[Installed guide](../../../sdk/python/README.md) · [Parity rule](parity.md) ·
[Earlier discovery trial](discovery.md)

An editor sees the curl at frame 48. The animator keyed it at two seconds.
Both are right at 24 fps. The SDK keeps the original unit and now tells
the editor how to address that exact key.

```python
from nothing.animation import seconds

scene, curl = espresso()
curl.set_key(at=seconds(2), value=.85)
```

The largest difference appeared when a new recipient had the working
handles but had never seen the authoring script. On dev13 that recipient
read the generated XML to find two answers. On the final dev14 wheel
another recipient chose both corrections from the exceptions alone.

## Three independent first cuts

Three fresh coding agents each received a brief, Python 3.13, the dev13
wheel and the import name. They could inspect public help, signatures,
module output, installed metadata and their own files. They had no
repository, library source, contributor instructions, network, examples
outside the wheel or renderer feedback. Each recorded initial guesses
and predicted frames 0, 48 and 95. The retake arrived separately with
a deliberately bad first edit. These mistakes were supplied probes.

All three initially expected to construct a `Drawing`. All found `Scene`
through the installed help and completed a first film. The star author
initially used a literal output directory from the starter and corrected
the destination. Each film runs for 96 frames at 24 fps. The authoring
scripts write editable drawings and a short timeline.

| Brief and surprise | First refusal on dev13 | Recovery and independent check |
| --- | --- | --- |
| [Daystar](../../../sdk/python/examples/daystar.py) draws a curl. Bring it from 50% to 85% at frame 48. | `no end key at frame 48` | The guide explained the unit. Only the value at `2s` changed. The cup and star stayed fixed between takes. Pixels differed on frames 13–83. |
| [Rise and Shine](../../../sdk/python/examples/rise.py) wakes twins. Let only the right one sleep through 48. | `shot 'pip' has no parameter 'awake'` | The author checked the spelling and replaced one placement's `wake` schedule. The shared file and left half stayed identical. Pixels differed on frames 1–79. |
| [Sleep Tight](../../../sdk/python/examples/lullaby.py) draws a trail. Double the density. | One held key needed a second key. Two zero keys then failed the positive spacing check at frame 0. | The author kept the live brush and held 29.5 at both ends. Changing the constructor from 59 to 29.5 gave the same 96 pictures with a single changed field. The sky, moon, tip and trim were unchanged. |

Every rejected edit left the working bytes unchanged. Each author
recovered on the same handle. The take-home scripts use the existing
[`_short.py`](../../../sdk/python/examples/_short.py) wrapper and expose the
retake as a flag. They keep the independent artwork. Only the stars use
a different editing strategy, since that change stays constant throughout.

## Repeat the handoff

Give a new recipient the result of `daystar.espresso()` and `rise.pair()`
as two opaque pairs. Provide the frame rate and these notes. Let the
recipient inspect serialized output. Record when they need it.

```python
scene, curl = espresso()
film, right = pair()
# Try each independently. Preserve both works after each failure.
curl.set_key(frame=48, value=.85)
right.parameter("awake", [(48, 0), (80, 1)])
```

Keep the cue and its unit. Replace only the right schedule. Before
looking up help, predict the next call. Verify the two refusals against
`scene.freeze().ncf()` and `film.files()`, then compare successful edits
with the originals. Reading XML to **verify** a result is separate from
requiring XML to **discover** a call.

| Fresh recipient | Information needed to choose the next call |
| --- | --- |
| dev13 | The trim XML supplied `2s`. The performance in the parent supplied `wake`. Public help explained the calls. |
| First dev14 candidate | Both errors supplied the right arguments. `from nothing import seconds` failed. The recipient found the import in `nothing.animation`. |
| Final dev14 | The error included the import. Both predictions worked. Public help was still useful to find the snapshot methods. The recipient inspected the output only to verify the two edits. |

A separate agent started with the updated brush help. It found
`stroke.brush`, rejected direct assignment and rebuilt a static trail
using 12 instead of 24. That check used a relative asset reference and
compared bytes only. The actual film above exercises the reader with
the supplied SVG.

## Decisions

Apply the [six review questions](design.md#six-decisions-for-every-proposal)
to recovery as part of the authoring contract.

- **Fallback.** The author can keep side tables of addresses and names
  or read the generated file. The recipient experiment exposed the cost
  of losing that context.
- **Ship in the alpha.** Keep actionable refusals on the existing calls.
  Withdraw a hint if a valid counterexample points at the wrong track,
  control or clock. Never apply a suggested edit automatically.
- **Ownership.** Ring 1 knows a local track and a frozen shot. A path
  to another file does not establish its inputs. N4 checks those on
  handoff. No renderer, format or domain tool changed.
- **Names.** Keep `Scene` for working state and `Drawing` for a revision.
  Show that distinction in installed help alongside the route to the
  offline guide. Use a hex color there after exploratory guesses of
  `blue` and `orange` failed. Keep `seconds` in its existing module.
- **Interaction.** A key hint must resolve exactly on the selected track.
  A genuine miss offers no invented correction. When no track exists,
  explain that `set_key` replaces keys and a new track needs at least
  two. A frozen brush rejects assignment with `FrozenInstanceError`
  instead of the previous incidental Python `super()` failure on 3.13.
  Rebuild static spacing in Python or key the existing brush. Rebuilding
  requires replaying any unsaved changes outside that function.
- **Neighbors.** Offer a bounded list of eligible names on checked
  placements for both `parameter` and `delay`. Keep their namespaces
  separate. Preserve strict addressing, existing valid calls and
  serialized files. These trials support neither a universal setter
  nor a second discovery registry.

## Evidence and limits

[Retake tests](../../../sdk/python/examples/test_recipes.py) check exact
saved changes and recovery. [Native tests](../../../sdk/python/examples/test_native.py)
open fresh projects, seek out of order and repeat comparison frames.
For this review, strict renders of the independent originals and
retakes matched the final six projects frame for frame across **576 PNGs**
on Apple M4 Pro Metal. All six native exports had empty diagnostics.

The private wheel passed 349 checks on each Python from 3.11 through
3.15, plus five replacement checks on 3.13. This includes 210 producer
tests, 44 parity checks and 41 native film checks on each interpreter.
All 31 installed guide programs ran. Pyright checked those programs
and the three scripts against the installed package. A fresh offline
install from the extracted kit reproduced six project folders byte for
byte. The separate format and editor suites passed 77 and 132 tests.

The [structural inventory](../../../sdk/python/parity/README.md) remains
unchanged. These are seven independent agent sessions, with one recipient
per handoff condition. They establish specific discoverable paths and
remaining costs. Human usability, every diagnostic, platform support
and release readiness remain open. The [M6F audit](release-profile.md)
checks the installed package and retains the
[known playback limits](rigging.md#limits).
