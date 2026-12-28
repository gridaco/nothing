# Can the next artist deliver the revision?

**M8 · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Milestones](milestones.md#next-decisions) · [Package guide](../../../sdk/python/README.md#choose-a-setup)

**Optional artist handoff.** The installed package, upgrade and rollback,
and a blind coding-agent rehearsal passed on one Apple Silicon Mac.
The artist session on another Mac has not run. Its earlier release
hold is superseded by the [agent-facing scope](milestones.md#next-decisions).
Keep the change order separate from the rehearsal below.

## Artist session

The artist receives the approved [PIP! retail project](pip.md), editable
studio, typeface and notice, private wheel, offline guide, setup checks
and a blank worksheet. A separate facilitator packet holds the fresh
change order, review frames, scorecard and comparison script. Neither
packet includes Nothing. Keep the working copies and results private.

1. Observe a practicing motion designer or animator on another computer.
   Record their prior exposure, Python, OS, native build and help required.
   Verify the wheel, reader and all four entry points in a fresh environment.
2. Capture the artist's predictions before playback. Rebuild, inspect and
   compare with the approved work. Record differences before helping.
3. Release the change only after intake. Save their predicted trims,
   affected assets and protected cuts before editing. Preserve the first
   failed attempt and recovery. Distinguish prompted checks from surprises.
4. Rebuild from the returned source, move the project and reopen every
   entry. Check cuts, adjacent frames, a repeated seek, effects, markers,
   dependencies and a subsequent change. Record artist and producer
   judgments separately from the technical checks.

The facilitator's comparison passed a timing control and rejected four
deliberate errors in a sound offset, marker, picture trim and protected
drawing. It cannot assess art direction. The SHA-256 of the withheld
order is `f7fe36a81d0a7ccd9a78ea35382061d4c3d11184064ef9c93796138d743a3d99`.
This identifies the text without asserting an external timestamp.

## Midnight Cherry rehearsal

A fresh coding agent received the original 43-file project and the final
dev19 wheel. They predicted all three edits, rebuilt every file, checked
the cover and reviewed 61 strict frame requests before getting a separate
brief. Add a five-second store spot with a night-market treatment. Keep
every approved file and the original portrait ending.

The store cut already skips 12 frames. Starting at drawing frame 24
therefore requires an additional 12-frame trim. The author gave a fresh
edit the new name before taking the excerpt. The following uses the
studio's local `edit` function and its original shot list.

```python
late = edit("night", DISPLAY, size=special.DISPLAY).excerpt(
    start=24 - DISPLAY[0][2], duration=5 * 24
)
late = late.replace_source("shots/display-double.nothing", "shots/night.nothing")
```

| Prediction | Result on dev20 |
| --- | --- |
| Hide the landing at source 18. Keep the next at 99. | The first marker projected to −6 and stayed hidden. The second appeared at 75. The sign-off marker appeared at 110. |
| Preserve the cut's effects, including a partial tap. | All 14 placements matched. The first two frames retained the tap's silent tail at offset 6. Dropping that row would pass a sample-only check. All 240,000 stereo sample pairs matched before encoding. |
| Change the product shot only. | The first 84 frames changed. All 36 sign-off frames matched the approved portrait cut exactly. All 246 strict requests, including repeats, passed. The export decoded to 120 frames at 1080 × 1920, 24 fps, with stereo 48 kHz audio. Both channels aligned with the source mix. |
| Keep the work editable. | The moved studio rebuilt all 49 project files byte for byte. The 43 approved files and each cut's dependencies stayed intact. Renaming Midnight to Moonlit changed only the new drawing, including both badge and can. |

The artistically significant work was in the new 108-line drawing module.
Seven lanterns swing over a stall, with the tassels following five frames
later. The author raised the wire and moved sparks after seeing the type.
The rehearsal added 125 Python lines and removed nine, including the
studio changes to reuse the original performance. A prompted missing-face
trial failed and recovered on a copy. This measures neither artist
preference nor time saved. It is a further revision of one production.

## What the build proved

| Control | Observation |
| --- | --- |
| Package identity | Two private dev19 wheels differed in the starter and guide. pip 25.3 accepted an upgrade while retaining stale instructions. Both upgraded normally to dev20. All 32 files in the two import packages match final dev19. Give each changed trial a fresh development number. |
| Clean installs | CPython 3.11.14, 3.12.12, 3.13.11, 3.14.2 and 3.15.2 each passed 342 checks. Repeating 289 of those checks from the extracted archive outside the checkout required no Nothing. The wheel rebuilt byte for byte with uv 0.9.26. Both artifacts passed Twine strict checks. |
| Upgrade and rollback | On all five interpreters, install editor-only `0.0.1a1`, then dev18, final dev19 and dev20. Reverse the sequence. Six editor checks passed at each step. The old editor reopened the saved drawings and edited one starter shot. Python 3.9 and 3.10 refused dev20 and retained the old editor. |
| Native checks | On Python 3.13, 45 native examples ran from the source archive and 65 parity checks ran from the repository, including 33 picture checks. Counts overlap the install checks. Python 3.12 repeated the 45 and 33 with the optimized CLI. The [project font check](../../../sdk/python/parity/test_delivery.py) used to require two checkout files from inside the archive. It now runs in repository parity, including on the reader-only path. |
| [Stellar Parallax](coordinated-motion.md) | Both 57-file edits reproduced. Two illegal landings left no delivery. The repair matched the approved edit. Each 720-frame excerpt matched 2,521 active source addresses. All 76 strict picture requests passed. Avenir Next was installed here. Rebinding the family changed the measured width. |
| [PIP!](pip.md#what-transfers-across-productions) | Both the 34-file first cut and 43-file retail project reproduced. All 120 effect placements matched their windows. The booked mix stayed intact. The original overlap refusal, stale receipt, missing alternate font and follow-up label edit all reproduced. The project supplies its own face. |

Native checks used a Mac with Apple silicon. The rehearsal
used debug and optimized builds from the local working tree. There was no
second machine, Windows or Linux qualification, physical display check
or human screening. An isolated font rebinding leaves the installed font
set unchanged.

## Release scope

Keep the [documented core](compatibility.md#what-an-author-can-depend-on)
as the first candidate for support. Keep project delivery, film tools and
inspection experimental. Keep the editor import separate. The
[structural profile](release-profile.md#scope) still covers 747 Level 1
and 26 approved brush observations. Its [playback limits](release-profile.md#where-the-promises-stop)
and trial exclusions stand. No new authoring API or file syntax follows.

For public alpha, name the supported operations, platforms and reader builds.
The earlier local CLI handled inspection but rejected entry-bound measurement and
the valid [later key](authoring-review.md#saved-parameter-timing). The
development CLI has local dynamic-library dependencies. Test its
installation and behavior on the recipient machine before relying on it.

Keep [publication](../../RELEASING.md#libnothing-and-the-runtime-version) a
separate decision. The package is marked private. The release tag,
ancestry, protected publishing path and registry verification remain open.

| Artifact | SHA-256 |
| --- | --- |
| dev20 wheel | `4c4dd1041788405f6b9718ee9869527437e3a0743058f665d5113283c95c96fb` |
| dev20 source archive | `a5bd3c08d0b7a883f2ec2d46e5dd2323f2401d555a82d85cdb57ad9ac721567b` |
| Nothing debug | `210183d8bf891a63227bf3255c01c9d3fc2c3147e4e641e2bc5f4c6db1ea4877` |
| Nothing optimized | `99c747fbea6c7a547c72742bfc54c25f3f49634bdefa60d614d35563fac7c7f1` |
