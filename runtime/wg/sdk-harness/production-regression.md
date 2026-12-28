# Can an earlier film survive another edit?

**M14D · 18 December 2026 · Private Python SDK 0.9.9.dev31**
· [Controls](milestones.md#controls-carried-forward) · [Dev20 baseline](artist-handoff.md#what-the-build-proved)

**Both productions passed.** The [independent production](afterglow.md)
followed this regression. The authoring scripts ran unchanged.
The PIP! checker that edits a saved
drawing needed one change to import
`nothing.editor.Project`. The Stellar review still accepted `trim`.
Switching that call to `crop` reproduced all 58 review files.
No film required a format migration or a new SDK operation.

## What to protect

Before rebuilding, name the entry points, protected intervals and
expected source windows. Save the earlier delivery separately. Compare
project bytes, reopen each entry after moving it, then check pictures
and sound against those expectations. A receipt can verify a perfectly
intact delivery in which the wrong shot changed.

The [maintained case](../../../sdk/python/harness/delivery_pictures.py)
uses a moving badge. The preview follows the master. A booked ad keeps
the earlier artwork at the same in-point. Overwriting the shared file
passes a new receipt check and changes both. Give the replacement its
own path, redirect the master and regenerate only the preview. Compare
every frame of both short edits after reopening, including a backward
seek. Keep the choice of protected cuts with the production.

## Stellar Parallax

| Revision | Independent check | Dev31 result |
| --- | --- | --- |
| [Original and retake](stellar-parallax.md#the-retake) | Rebuild the two original edits, then the SDK versions, the insertion and the repeated-glass review with dev20 and dev31. | All 343 files across six builds matched between wheels. The retake changed three drawings and two indexes. The bank cue moved from 3974 to 3958 past the fixed credit at 3960. |
| [Insert 48 frames](project-time.md#the-telescope-edit) | Replay the preceding orbit and train from 2256. Leave the caption track clear during the insertion. Test both sides of every cut. | The telescope starts at 2352. The 24-frame overlap ends at 2376. All 50 caption cues retained their text and style. The telescope caption enters at 2353. |
| Protect the ending | Take the last 720 frames at 3360 and open that edit as a child at in-point 48. Compare its next 672 frames with the original closing cut. | All 2,346 active source addresses, 11 marker occurrences, pre-encode RGBA and decoded stereo samples matched. The longer excerpt matched 2,521 source addresses. Its last train frame is 4031 at 719. Frame 720 is excluded. |
| [Move the fourth landing and reduce drift](coordinated-motion.md) | Keep the last landing at 1799 and answer at 1803. Check all 205 trace positions. Retry two impossible landings. | The eyes turn at 1790 and the bracket lands at 1792. Annual drift falls from 164 to 88. Recovery restored all 57 files. Only ruler and telescope differed between cuts. All 76 strict requests matched the saved dev20 PNG hashes. |
| [Replace two uses of the window](delivery.md#keep-both-trims) | Rebuild the producer board and use the original silent 480-frame movie. Keep source windows [0, 240) and [408, 480). | Both 57-file deliveries reproduced. The 720-frame replacement ending matched the earlier RGBA and decoded train digests. The short movie, missing inputs, stale request, changed trim and changed media were caught. The original still verified. |

The six editorial builds reopened from new locations. We checked
117,597 active source addresses across 28,272 frame states in 13
timeline entries and reopened six covers.
The [installed face](measurement.md) is Avenir Next on this Mac.
“Made with” measured 145.44 in the master and excerpt. Rebinding it in
an isolated project changed the advance to 154.68. Removing that face
failed without fallback.

The revised 4,080-frame master decoded at 24 fps. For each of its three
train placements, both channels matched the intended source better than
either one-frame slip or a channel swap. Minimum correlation was 0.9997
after excluding one frame at each AAC boundary. Both 552-frame review
exports matched the earlier pre-encode picture digests and shared the
same decoded train audio.

### What survives a change of viewpoint?

We tried 64 mm in place of the original 60 mm eye separation. In the
supplied [perspective trial](stellar-parallax.md#what-the-reader-could-miss)
one camera track moves three planes. In the Python film one constant
regenerates the shifts and the compensating hand motion. Only two of
57 files changed. Returning to 60 mm restored all 57.

At 300 mm the hand shifts 320 pixels instead of 300. At 200 mm it shifts
480 instead of 450. Patching only the saved hand slide misses the catch
by 20 pixels at 179. The coordinated rebuild lands on target. At 199
the camera has returned but the catch still holds through 203. The
revised reach remains visible. Keep the author source for that relationship.
The baked drawing retains independent keys. Perspective authoring stays
outside the [ratified profile](../../../sdk/parity/capabilities.md).

## PIP!

The first 34 files and all 43 retail files matched dev20. A second
process reopened all seven entries after relocation, including both
covers. We checked 3,563 active source addresses and the excluded ends.
The original [overlapping effects](pip.md#what-broke) still failed
before delivery. The repaired mix kept both tails.

| Revision | Dev31 result |
| --- | --- |
| [Reorder the solos](pip.md#move-the-solos) | All 432 locked master frames in [0, 144) and [432, 720), 96 moved Orange frames and 84 retained Pear frames matched. The new Cherry contacts are at 162 and 243. All 12 extra frames differ from one another. All 120 effect placements matched their intended windows. |
| Keep the booking | Both 144-frame bumper exports were byte-identical. The opening and closing master mixes and the booked mix matched before encoding. Both covers matched across 109 frames. |
| Fit the portrait | Contacts moved to 6 and 87. The headline, name and can stayed inside the product margins. The logo and tagline fit all 22 settled frames. Decorative glints still cross the margin on 55–63, as in the earlier delivery. |
| [Change the label again](pip.md#change-the-label-again) | “Wild” changed only the two special drawings. Editing the regular badge reached both booked and main cuts in the first delivery. A separate copy protected the master. In retail the master and portrait stayed unchanged. |
| [Change just one binding](delivery-review.md) | The 42-unit label measured 301.938 in both layouts. Rebinding the display alone changed it to 291.270. Root inspection missed a missing bumper face. Full delivery caught it, then caught a broken cover. Repair restored all 43 hashes and four entries. |
| [Replay the completed coding rehearsal](artist-handoff.md#midnight-cherry-rehearsal) | All 49 files, the 246 strict samples and the encoded spot matched dev20. Against the earlier display, 84 product frames changed and 36 sign-off frames held. All 14 effect windows and 240,000 stereo pairs matched, including the silent tail. |

## Repeating the checks

This run used CPython 3.13.11, the [M14C wheel and release CLI](../../../sdk/parity/semantics.md#regression-results),
Apple silicon, FFmpeg and ffprobe. Fifteen strict Nothing exports
covered 10,488 frames including repeated material. All decoded video
timestamps, stream lengths and stereo 48 kHz profiles passed. The
side-by-side review is an additional composite. Historical picture
comparisons cover the saved samples and passages specified above.

For a repeat on this machine, compare the `rgba_sha256` field of
`nothing export --strict` before checking the encoded streams.

| Native export | SHA-256 of the frames supplied to the encoder |
| --- | --- |
| Stellar revised 4,080-frame master, new reference | `e28179ef280bc65ad5051669944ca4a186457ba51e228e33c5930ee72c41f429` |
| Stellar protected 672-frame ending, both paths | `f94f0419d6e22f54786ba043e81d9f9fadf3104a2e5ffe067f8576020a15a4c4` |
| PIP! retail master | `9dc9c20463781da3fe91591419c7ac13fd736e69dc625ac4561c60495b86b284` |
| PIP! booked spot, both deliveries | `a42d9efef189fc452d1a7397c9c7e59204b6ec37ae26f4de0e199fbc0952effa` |
| PIP! portrait display | `aac6f0079b8f61ebe2548d25ae08d780786689abb7122cafe9b14c3f319b4826` |

From `runtime/` with the installed wheel, [fixtures](../../fixtures/README.md)
and release Nothing available, run the public-input regression with
`NOTHING_BIN="$PWD/target/release/nothing" python -IB ../sdk/python/harness/check.py --pictures`.
The [harness](../../../sdk/python/harness/README.md) also supports motion
and preview checks. The private films, render batches and full receipts
stay outside Git. Reuse the original frozen inputs for production trials.
This was one-machine technical evidence. The [artist session](artist-handoff.md#artist-session)
remains pending.
