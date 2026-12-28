# From an installed wheel to an editable film

**M2C · Internal discovery trial · 15 December 2026**

Six fresh authors each made a seven-second film, cut two drawings together,
exported it and delivered a surprise revision. All six succeeded. The most
useful addition was a working two-shot example in the installed package.
Both authors without it generated a starter project to learn the timeline
syntax. All four with it went straight from the installed example to their
own timeline.

## Two briefs

**Parcel tracking.** A package rolls past the last stop. Change the label
from “Packing” to “Out for delivery” at frame 36 and “Delivered” at 84.
Cut to “At your old address.” For the revision, insert “Almost there” at
60 without changing how the package moves.

**The baker.** Show “I bake” and then “for my dog.” at frame 60. Highlight
one word at a time, with no highlight during pauses. Cut to “He pays in
tail wags.” For the revision, add “only” on frames 36 through 51. Keep
the second page and every other word on time.

Both cuts originally changed shots at frame 120. Move the cut to 108
while keeping all 168 frames and the same end-card drawing. Each film
uses type and simple shapes at 1280 × 720 and 24 fps. The words are timed
visually. The films are silent.

## What the authors found

| Installed variant | First attempted import, parcel / baker | Source of the edit syntax | Tools used for the change |
| --- | --- | --- | --- |
| Current private wheel | `nothing` / `nothing` | Both inspected a project from `nothing init` | Group opacity and span fill holds |
| Installed guide | `libnothing` / `libnothing` | Both used the installed two-shot example | Group opacity and span fill holds |
| Guide with optional recipes | `nothing` / `nothing` | Both used the installed two-shot example | Both chose `during`. The baker also chose `Word`, `pages` and `cue` |

Both failed imports recovered from distribution metadata. All six checked
the CLI's timeline help, which offered rename. All six wrote two V1 rows
with Python and saved drawings through `scene.freeze().ncf()`. None needed
a private call, a Python frame loop or help from the host to write the edit.

The prototype put **Import nothing as n. Run python -m nothing for an
editable film example.** in the distribution summary. Its description
and module entry point both showed the same complete script, from a
blank directory to checking, rendering selected frames and exporting.
The package docstring pointed there. All four authors with access ran
the entry point. The experiment bundled these changes, so it cannot
attribute the result to any one of them. The baseline `0.0.0.dev1` wheel
lacked that entry point. The [internal alpha](alpha.md) includes it.

## What survived a change

### Separate motion from copy

Two parcel authors initially derived the physical scan stops from the
list of labels. One also used the cut frame to set the speed of the
package. Both caught the dependency during revision. The third author
had already separated the clocks and changed just the labels and cut.
The optional visibility helper did nothing to prevent this mistake.

```python
# The delivery route still has three stops when the copy has four beats.
statuses = [(0, "Packing"), (36, "Out for delivery"),
            (60, "Almost there"), (84, "Delivered")]
route = [(0, 205), (36, 575), (84, 1075), (120, 1320)]
runner.x.linear(route, fill="freeze")
cut = 108
```

Use one variable for the end of one placement and the start of the next.
Keep local motion on its own clock. Show this in the installed example.
Two adjacent shots give little evidence for a new
[edit API](domain-ledger.md#d01).

### Keep page timing independent of word timing

The baker using the private recipes added a single word record and
changed the cut. The break stayed before the ID `for`. The first page
was visible for eight frames before the first highlight and for eight
more after “only” ended.

```python
# Private trial, shortened from the revised film.
from nothing.recipes import Word, pages

words = (
    Word("i", "I", 8, 17), Word("bake", "bake", 17, 36),
    Word("only", "only", 36, 52),
    Word("for", "for", 60, 69), Word("my", "my", 69, 78),
    Word("dog", "dog.", 78, 101),
)
lines = pages(words, break_before=("for",))
```

Both other authors kept the words in two ordinary Python collections.
They inserted one tuple into the first collection. One reduced the
first page's type size to fit. For a fixed script, explicit lines worked
just as well. For an incoming transcript, the earlier
[interview revision](five-edits.md#text-choreography-and-captions)
shows why a stable break can matter. The IDs stay in Python.

### Remove the helpers

The reviewer rewrote both recipe films and their revisions using only
the original installed wheel. All eight drawings and four timelines
matched byte for byte. These controls isolate the same artwork and
timing. The six independent authors were free to choose different art.

| Candidate | Decision after removal |
| --- | --- |
| Installed example | Carry it forward to the internal alpha. Start with the import, two shots, one shared cut and the exact Nothing commands. |
| [Visibility interval](domain-ledger.md#d26) | Keep testing as a Python recipe. Both authors chose it. It hides the different key sequences for a finite window and a permanent reveal. An independent fade remains untested here. |
| [Word and page records](domain-ledger.md#d22) | Keep optional for a flat transcript. Test a second incoming revision with repeated copy. |
| Span cue | Keep as a short example. A span plus two fill keys did the same job. |
| Text measurement | Keep the [layout investigation](five-edits.md#text-measurement) separate. One author corrected an underline by 19 px after preview. |

No new primitive, binding or saved-file change was required for these
two briefs. Neither film tests a history-dependent source or the handoff
of a drawing to another artist.

## Evidence and limits

Each author started with the distribution name, an isolated Python 3.13
environment, a compatible Nothing executable, FFmpeg and a brief. Instructions
excluded the checkout, implementation source, web, contributor skills,
other authors and previous conversations. This was an instruction boundary
on one machine. The authors used the same model. Each cell had one author.
These observations support a workflow. They cannot establish user
preference or a speed advantage.

The baseline was `libnothing 0.0.0.dev1`. The private variants kept the
drawing, source and render modules byte-identical. All 26 package tests
passed on each installation. Both installed examples exported the same
72 frames. The controls and all 12 author projects rebuilt byte for byte.
Checks covered the authored visibility and fill tracks, the cuts, silence,
the original file hashes and the unchanged parcel motion and end cards.
Repeating all 12 strict exports on Apple silicon gave identical
decoded video across 2,016 frames. The repeat check compares each export
with its own rebuild. Native export requires graphics access and fonts.
The trial did not test another machine or a published distribution.
