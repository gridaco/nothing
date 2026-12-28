# Afterglow

**M14E · 18 December 2026 · Independent production**
· [Milestones](milestones.md#next-decisions) · [Earlier films](production-regression.md)

**Passed internally.** An independent author built two synchronized films,
then added a third starting halfway through a message. A new recipient
changed the time again without editing Python. Keep the two font examples
and the [loop comparison](../../../sdk/python/harness/delivery_pictures.py).
See [M14F](promotion-review.md#one-frame-changes-the-meaning) for the
next edit and the decision on timeline structure.

## The first handoff

Commission a silent aquarium installation for two neighbouring screens.
One luminous jellyfish sends a pulse through a drifting group. The entrance
shows the exhibition name and visiting hours. The projection plays the same
art continuously without type. Both must loop at 1920 × 1080, 24 fps for
16 seconds. Supply an editable project, the two films, a cover, cues for
both messages and the pulse, type with its notices and an offline rebuild.

A coding agent started with a fresh context. It received the brief, the
installed [dev31 wheel](../../../sdk/parity/semantics.md#regression-results),
its guides and examples, Aileron Black and the release Nothing CLI. Public
signatures and CLI help were available. No SDK implementation, earlier
films, design records or producer notes were supplied. The author chose
the art, structure and timing. This was one Mac with separate working
directories. The [artist session](artist-handoff.md#artist-session) on
another Mac remains open.

The producer saved the change order and both SHA-256 digests before
commissioning the film. These identify the private inputs. Separation
relied on the handoff protocol. The hashes alone cannot establish when
someone read a file.

| Input | SHA-256 |
| --- | --- |
| Brief | `751a0730624b171b40338f8d2becb2a0fc60540c7dd6ccee21b3fe1957bbe68c` |
| Withheld order | `4b3978dd797f02e11015c693f3bc742c4f0909644f86d8920c30ace4b3e15f82` |

Before drawing, the author predicted one shared scene, staggered responses,
periodic curves with a virtual key at 384, separate overlays, project-bound
measurement and an excerpt for the cover. Risks included path cost,
gradient coordinates, clipping, legibility and a duplicate endpoint.
The kit's Reef and Surprise examples informed grouping and cover design.

## What the author had to discover

The first failure was a font manifest. The installed guide named
`ncf-fonts.json` but gave no literal example. The author tried a families
map. Nothing expected a sequence. The author inferred the array of records,
rechecked the binding, measured the label and drew the en dash in the
hours as live text outside the narrower measurement alphabet. The first
render needed Metal access. The author also found an early light pulse
in review and corrected the initial opacity before the first keyed value.

The producer reproduced the rejected map. The [guide](../../../sdk/python/README.md#move-the-letters-experimental)
now shows the complete array beside the measurement example. Its face
gave the documented 301.938 units for “Double Cherry”. A different fresh
reader received the revised guide and type, bound the family “Quay” and
built “Last ferry” on the first attempt. It measured 199.332 units at
size 42, weight 900 before and after relocation. Both font checks and the
receipt passed. This small repeat checks discovery on one host.

## The change after delivery

The original exports passed timing and silence checks. The producer
reviewed the pictures, checked the 33 distinct sampled positions per
screen and rebuilt the ten project files byte for byte. The frozen copy
includes the original studio, kit and both movies. The record puts
the order digest at 10:33:15 UTC, the frozen first delivery at 10:43:59
and the copy of the order into the author's new directory at 10:44:09.
The subsequent full frame comparison used the same project bytes.

The first screening sold out. A third screen in the queue must open on
entrance frame 276 with “7 PM SOLD OUT” and “NEXT ENTRY 9:30 PM” already
visible. Keep the original title and motion, mark the former loop point
and make the admission time easy for staff to change. Protect both earlier
films and the cover. The author wrote down these predictions before editing.

| Lobby frames | Entrance frames | Expected picture |
| --- | --- | --- |
| 0–59 | 276–335 | Second half of the new sign, starting at sign frame 60 |
| 60–107 | 336–383 | Water and animals |
| 108–155 | 0–47 | Original restart without a duplicate endpoint |
| 156–251 | 48–143 | Original title |
| 252–323 | 144–215 | Pulse through the group, peaking at 288 |
| 324–383 | 216–275 | First half of the new sign, leading into sign frame 60 |

The author read the timeline guide and `help(Timeline)`. They used
`replace_source` on the entrance and took two `excerpt` cuts. The
first excerpt supplied the mid-sign in-point automatically. They
copied the rows, including their source starts, onto a new timeline.
The public placements alone cannot carry the ruler cues. The author
reissued the three known cues at `(old_frame - 276) % 384` and added
the join. The original `fridays` identifier and label still describe
the old sign. That label can mislead an operator reading the new edit.

The second failed prediction concerned paths. The new edit could refer
to `../sea.nothing`. Measuring against a font at `../type/Aileron-Black.otf`
failed. The [reader](../../format/src/fonts.rs) requires each pinned
entry's fonts under its own directory. The author put the manifest, face
and notices beside the lobby edit. The new entry added six files in all.
The same reader who made “Last ferry” tried the updated guide with a
second entry. Both cuts shared the drawing and retained their local
bindings and the same advance after moving. The first attempt passed.

## What survived

The producer installed the supplied wheel offline in a fresh Python 3.13
environment and rebuilt each delivery in a different location. All 10 and
16 project files matched their submissions. Whole-project verification
and individual opens included the projection, lobby when present and
standalone cover. All recorded inputs remained in the moved project.

| Check | Result |
| --- | --- |
| First pair | All 168 positions outside the two sign windows matched across screens. The other 216 differed. Standalone title and hours renders held identical type for 73 and 97 consecutive frames. |
| Lobby | All 384 animal addresses, 96 title addresses and 120 update addresses matched the predicted clocks. Inspection gave the join at 108, title at 156, light at 288 and details at 324. |
| Changed pictures | Exactly 120 differed from the rotated entrance. All 264 protected pictures matched. The sign alone held the same pixels from local frame 12 through 108 inclusive, across restart. |
| Continuity | All 384 pictures per loop were distinct. Every repeated request agreed. Mean absolute 8-bit RGB change at the lobby restart was 2.58. At the old join it was 2.99, matching the original wrap. Both were close to the adjacent steps. |
| Protection | Both original MP4s and all ten earlier files stayed byte-identical. The cover uses two scene references at the frame 90 pose. Its composite differs slightly from the two-track entrance. Compare its own approved pixels across deliveries. |
| Recovery | Removing the face broke the entrance and cover. Removing the cover failed receipt verification. Restoring each file recovered the same receipt. The earlier receipt still passed with the new lobby present because the original entries do not use it. Check the expanded receipt separately. |

### The next edit

A fresh recipient got the revised delivery alone. The film's argument
parser rejected `09:75 PM` with valid examples and left the destination
available. It did not identify the invalid minutes. The same command
with `09:45 PM` worked without a source edit. The lettering kept the
leading zero and refit the second line from 75.72 to 71.24. Only
`lobby/update.nothing` changed. The producer independently repeated
the retry and checked that an attempted overwrite of the booked folder
failed without changing its contents.
The dev33 rebuild matched the recipient's dev31 project byte for byte.
The time change affected 118 pictures, all inside the notice. The first
two frames of the entrance animation show only the unchanged headline.
The 9:30 receipt rejected the 09:45 file. The new receipt passed,
failed on removal of the lobby face and passed after restoration.

### Creative review

The blue silhouettes, warm ribbed bell and delayed silk give the light
a visible route through the group. The second pass cleared the lettering
of the upper-left tendrils. The lobby uses apricot for the warning and
ivory for the new time. The two lines stay put while the animals swim.
A separate agent saw nine sampled frames without the brief and read
the event, venue, hours and wave correctly. A visitor who sees only
the hours may miss the venue. The samples cannot establish readability
at exhibition distance or the behaviour of a physical looping player.

## Two ways to cut the loop

The producer tried two placements of a child timeline instead. Its
ruler cues projected automatically. All four visible positions and
all 21 requested lobby pictures, including four repeats, agreed with
the author's edit. This keeps the child as a separate entry to package
and check. The author's version keeps all five rows editable in the
lobby and needs a separate record of the original cues.

The [maintained test](../../../sdk/python/harness/delivery_pictures.py)
checks both arrangements at every position in a twelve-frame film,
including a clip marker on the exact split. Moving one in-point back
one frame still passes a fresh receipt. It duplicates the last picture
at restart and omits a source picture. Run the [harness](../../../sdk/python/harness/README.md)
with `--pictures` from `runtime/` using an installed wheel and the Metal runtime.

Keep the pulse, line fitting, opening hours and choice of protected
entries in the production. The two approaches use existing operations.
Before adding a concatenation or marker API, test a received edit
whose cues the author does not own, including clipped ranges and
conflicting names. The two approaches here share one production and
cannot count as independent demand for a new helper.

## Reproduction record

All three strict exports had 384 H.264 pictures at exact 1/24-second
intervals and 768,000 decoded silent stereo sample frames at 48 kHz.
Independent strict PNG batches decoded to the same RGBA hashes as the
export receipts. These hashes identify this run on Apple silicon.
Keep full artwork, private briefs, source kits and review media outside Git.

| Film | SHA-256 of pre-encode RGBA |
| --- | --- |
| Entrance | `67afa44f6192e31118ea392271a2925c1ffd533185043250a7a88963a9b63601` |
| Projection | `ec8b35fc04f3263a09a785d193ab217e62ddec4f8c86889b00d5cb931128f6a0` |
| Lobby | `0a0c91975ed8b1171df7f474f296719454c7996c605aa143f12d5ae9acb2065c` |

Both author deliveries and the staff handoff used dev31. The guide is
installed metadata, so [each trial](../../RELEASING.md#libnothing-and-the-runtime-version)
has a fresh private version. Dev32 supplied the array example. Dev33
added the independently opened child. All 35 Python package files and
the 23 JavaScript archive files outside `package.json` matched dev31.
No writer, format or runtime behaviour changed.

| Private archive | SHA-256 |
| --- | --- |
| dev32 wheel | `716b4f1b4276b9b4932dd4474b98c56f566716c5d3bcb010668ff0b289247efa` |
| dev32 source | `ecdac6bf61ddf030fba4a8425c56aaffb64b4c2db2c04deb584897b908b5608e` |
| dev32 npm | `0626940a883746a8a569e5f35777542cb39691c083bda7d58cb1bbcb50ecda1f` |
| dev33 wheel | `caf9372b5ce108f1eaed0b5034cbf26e4b5ac5108cf614abf25a8567ebacddc8` |
| dev33 source | `32f19a18dc1736f8bc00d705c728bd3e74c296c16d8447b610f4062efefa7c49` |
| dev33 npm | `c7fc982733ac68f056d6d1e0ae158e2b918494022276dc45f6283edfbd4b855e` |
