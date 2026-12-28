# PIP! · Little fruit. Big pop.

**M7E · Production 2 · 17 December 2026 · Private libnothing 0.9.9.dev18**
· [Production 1](stellar-parallax.md) · [Decision ledger](domain-ledger.md)
· [Next decision](milestones.md#next-decisions)

**Can someone change the campaign without changing the ad already booked?**
A ring pull snaps, three fruits introduce themselves and the cans line up
for a pack shot. The original 30-second film shares its Cherry drawing
and sign-off with a six-second landscape ad. The surprise was a new first
solo for Double Cherry, another landing, a portrait display and a firm
instruction to leave the paid ad alone.

The second author delivered all three editable cuts in one project with
the existing wheel. The booked MP4 matched byte for byte. A later edit
to the regular Cherry drawing reached only the booked spot. Keep the
existing project and delivery trials. The strongest new question is how
an author measures text using the exact face shipped with a project.

## The handoff

The producer wrote the original brief and fixed the revision text before
making the artwork. The revision was hidden from the recipient. The
producer knew it, so the first studio's organization is a possible
advantage. The SHA-256 of the exact change order was
`bca0e558aaa82f7c1dd7bc57e66be6dc2c1ba1b6ed7a5c352d9f150535b2e02e`.
This identifies the text. It has no external timestamp.

1. A fresh coding agent received the 46-file first delivery and its
   manifest. The kit included the film's Python, the private wheel and
   its guide. The author had a separate Nothing CLI, no prior conversation
   and no production notes beyond the kit. They reported using no SDK
   source checkout or private imports.
2. Before seeing the change order the agent predicted the pictures,
   trims and sound offsets. They reproduced all 34 project files offline,
   inspected both edits and the cover and exported both films.
3. Only then did they receive the change order and its digest, verify it and
   record their proposed cuts, sound, staging and review frames. They
   made the new art, editing choices and repairs in a separate studio.
   The producer checked the submitted files and ran further edits on copies.

The private kit preserves both submissions, the predictions, the first
failed studio and selected proofs. The working copies add type hints for
easing, scale and optional arguments, and clarify the retail guide. They
generate the submitted projects unchanged. This tests a recipient
working from supplied source. It leaves blank-page discovery and a
practicing artist's handoff open.

## Move the solos

All times are zero-based frames at 24 fps with exclusive ends. The
first six and last twelve seconds of the master stay locked.

| Solo | First cut | Retail cut | First contact in retail |
| --- | --- | --- | --- |
| Cherry | [336, 432) | Double Cherry [144, 252) | 162, then 243 |
| Orange | [144, 240) | [252, 348) | 270 |
| Pear | [240, 336) | [348, 432) | 366 |

Pear had finished its bow. The author trimmed its last 12 frames,
kept the source drawing and gave Cherry a second jump. A yellow iris
carried the opening into the new colour. Frames 143 and 144 match.
The midpoint stayed at 360, now twelve frames into Pear.

The studio kept an ordinary list of shot name, duration and first
source frame. These are the changed rows and the two short edits.

```python
before = (("orange", 96, 0), ("pear", 96, 0), ("cherry", 96, 0))
after = (("double", 108, 0), ("orange", 96, 0), ("pear", 84, 0))

bumper = (("cherry", 84, 8), ("signoff", 60, 0))
display = (("display-double", 96, 12), ("display-signoff", 48, 0))
```

The extra landing belongs to the drawing. The clock check belongs to
the edit. This reduction runs with the [installed timeline writer](../../../sdk/python/README.md#cut-a-film-and-a-trailer-experimental).

```python
from nothing.timeline import Timeline

master = Timeline(1920, 1080, fps=24)
master.marker("midpoint", at=360, label="Halfway check")
screen = Timeline(1080, 1920, fps=24)
for cut, shot, start, length, head in (
    (master, "double", 144, 108, 0),
    (screen, "display-double", 0, 96, 12),
):
    solo = cut.place(f"shots/{shot}.nothing", start=start, duration=length,
                     source_start=head)
    solo.marker("cherry", at=18, label="Cherry lands")
    solo.marker("encore", at=99, label="Second landing")

assert master.placements[0].source_time(243) == screen.placements[0].source_time(87)
```

In the full project the master and display each use their own drawing.
Both reuse the performance and the new paired pop. The display enters
at source 12. Its contacts occur at 6 and 87. Its sign-off starts at 96
and settles at 122. The original bumper enters regular Cherry at 8,
leaving four frames of the opening swipe. Its cues stay at 10 and 121.

The author intersected each sound's interval with the selected drawing
window. A separate control placed the full sounds beside a temporary
picture, took [an excerpt](project-time.md#two-kinds-of-marker) and
offset its audio rows. All 120 audio placements across the two original
and three submitted edits agreed on source, track, start, length and
in-point. The direct intersection avoided building a timeline per shot.

## What broke

- **Overlap.** The first build refused `A2 [112, 118) overlaps
  'sound/bounce.wav' [105, 113)`. No project was written. Moving the
  bead to A4 kept both effect tails and both cue times. The rejected
  studio reproduces this error.
- **Legibility.** Fonts resolved and the first layout passed validation.
  A droplet covered a letter, a glove grazed the name and a leaf touched
  the headline at the jump. The author changed the 45-unit name to
  42-unit cream type on a plum field, moved the droplets and restaged
  the reach and jump. A second proof exposed one low sign-off entrance
  frame. The author shortened the slide.
- **Measurement.** The producer tried `typography.measure("Double Cherry",
  font="Pip Sans", size=42, weight=900)`. The [installed-face query](../../cli/README.md#measure-one-line-experimental)
  refused the family. Each entry binds that alias to its own pinned
  Aileron Black. Nothing resolved it when opening the project. The editor's
  `layerGeometry` reported transformed layout with those bindings.
  Width alone would still miss a hand covering a letter.

The 1080 × 1920 display reserves 54 pixels on each side and 192 at top
and bottom. The headline, label and rigid can silhouette fit through all
96 product frames. The logo and line fit all 22 settled frames. The can
reached x=1015.90 against a limit of 1026. The group including decorative
glints reached x=1048.78, outside that margin on frames 55–63. The
author also checked the dark outlines across all 144 pictures. The
outline threshold depends on this palette.

## Change the label again

The regular and special editions share illustration code. Only the
special passes a label to the can. The portrait also uses a shorter reach.
Changing `EDITION` from `"Double"` to `"Wild"` in a copy changed just
`shots/double.nothing` and `shots/display-double.nothing`. Both the
headline and printed name changed. The edit names stayed as written.

A second test reopened the actual regular Cherry via the bumper with
`nothing.editor.Project`. It found the unique disc at radius 127, wrote 98, then
reopened and sampled the results. The indexes alone could not tell us
what would change.

| Starting project | What changed on the next saved edit |
| --- | --- |
| First delivery | Both the main solo and the booked spot changed. Neither index changed. |
| First delivery with a separate copy | Only the bumper changed. Master inputs and sampled frames stayed identical. |
| Retail delivery | Only the bumper changed. Master and display retained every input. The shared sign-off stayed intact. |

For the middle control, the original authoring script supplied `files`
and `master`. One direct use in that edit made this sufficient.

```python
regular = "shots/cherry.nothing"
separate = "shots/private.nothing"
files[separate] = files[regular]
files["composition.timeline"] = master.replace_source(regular, separate).index()
```

The same replacement on a timeline containing **two** direct uses
retargeted both. Substituting the special drawing alone in the first
film also kept its old 96-frame slot, markers and sounds. Keep
[replacement](delivery.md#keep-both-trims) precise. Selecting one
occurrence in arbitrary received work remains a different job.

A stale receipt detected the changed drawing. A fresh delivery passed
even when the wrong cut had changed. Approval still belongs to the
recipient. In a separate copy, removing only the bumper's font left
the root inspection green. Checking all entries refused the incomplete
delivery without writing the destination.

## What transfers across productions

| Question | Stellar Parallax | PIP! | Decision |
| --- | --- | --- | --- |
| Which times should move? | Insert time and extract a continuous train passage. | Reorder independent solos. Clip sounds to each appearance. | Keep [placements and source clocks](project-time.md). Let the film choose which events follow. |
| Which edits share a source? | Both train windows should switch takes. | The signed short must keep regular Cherry. | Keep explicit paths and separate timelines. Test the next saved edit before assuming independence. |
| What should travel together? | Paintings, brush tips, sound, credit and a cover. | Multiple cuts, pinned faces, effects and a cover. | Keep [delivery and inspection](delivery.md). Check each entry and preserve a receipt. |
| What drives the motion? | Distance along the trace and timed landings. | Poses, impact cues and a differently staged portrait. | This adds no evidence for [vertex progress](coordinated-motion.md) or a universal choreography tool. |

## Six decisions

| Question | Finding |
| --- | --- |
| Without another helper | The supplied studio, explicit shot lists and ordinary Python handled the revision. The excerpt and separate-copy controls tested alternatives. |
| Ship | Keep the existing private trials. Reconsider a scoped copy operation when two direct uses in one received edit must diverge without rebuilding the index. |
| Owner | The film's Python owns shot order, acting, cue selection and track choices. NCF stores editable artwork. The timeline stores placements. Nothing resolves type and samples pictures. The recipient approves changes. |
| Names | The author used the supplied terms for a spot, bumper and display. Independent discovery of a name for separating artwork remains unknown. Keep those campaign names local. |
| Ergonomics | A single copy edit reached both layouts. The one-frame error supported a precise repair. Visual interference needed actual proofs. |
| Neighbours | Retain `Timeline.files`, `replace_source`, `deliver` and `inspect`. Compare project-bound measurement with editor geometry under [D25](domain-ledger.md#d25) before extending the text API. |

## Evidence and limits

| Count | First delivery | Retail delivery |
| --- | ---: | ---: |
| Submitted studio Python, physical lines including blanks | 1,343 | 1,594 |
| Generated NCF drawings and physical lines | 9 / 38,635 | 12 / 50,374 |
| Timeline files and physical lines | 2 / 77 | 3 / 101 |
| Generated stereo effects | 15 | 16 |
| Project files | 34 | 43 |

- The original illustrations, wordmark, character motion and nonmusical
  effects were made for the film. The imported face is unmodified
  [Aileron Black](../../fixtures/fonts/README.md#aileron-black), supplied with its CC0 notice.
  The revision added 272 and removed 21 Python lines including 206 new
  lines for the special. Only the root timeline changed among the 34
  existing project files. Nine files were added.
- Fresh offline installs of the unchanged wheel reproduced both project
  trees on CPython 3.11–3.15. Pyright originally inferred integer scales
  and a single easing type from defaults. The prepared studios and
  checks pass Pyright. The raw submissions retain their original hints.
- Compared every native frame of both masters, both bumpers and the
  portrait, repeated out-of-order seeks and 57 cover frames per edition.
  All 432 protected frames, all 96 Orange frames and the 84 retained Pear
  frames matched with their reconstructed stereo source mixes. The extra
  12 frames were distinct. The first 96 display frames matched the
  revised source mix at [156, 252).
- Five strict Nothing exports on Apple silicon decoded at 24 fps
  with 48 kHz stereo. The 144-frame booked MP4 was byte-identical.
  Both channels aligned with their source mix. AAC is lossy. The tests
  used exact sample equality before encoding and correlation afterwards.
  The extracted kit reproduced the five exports and the 12-second
  comparison byte for byte on the same machine.
- One production, two coding agents including the producer, one Mac.
  No physical signage, cross-machine playback, human creative approval
  or productivity measurement. The [artist handoff](milestones.md#next-decisions)
  is optional.
