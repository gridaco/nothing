# What can the recipient verify?

**M12E · 18 December 2026 · Internal API decision against libnothing 0.9.9.dev21**
· [Milestones](milestones.md) · [Six decisions](#six-decisions)
· [Consumer checks](../../../sdk/python/harness/delivery_pictures.py)
· [M13E results on dev29](#m13e-results)

**Keep delivery explicit.** A sender can prove which files traveled
and a recipient can check what opens. A complete delivery can still
change the booked cut, miss a frame or combine two takes. Keep the
prior version available until the owner selects its replacement.

| Question | What answers it |
| --- | --- |
| What did I author? | `Timeline.files` returns bytes for the indexes and drawings I supplied. |
| Which files did this entry consult? | `inspect(entry).inputs` gives absolute paths on this machine. Repeat for each entry after a move. |
| Where is this source placed? | `report.uses(id)` filters structural occurrences. On dev29, `report.definition_ids` gives all known keys for this entry. |
| Did I receive the version the sender described? | Compare with the **earlier** receipt and reopen its entries. On dev29 a [second process](../../../sdk/python/README.md#receive-an-edit-in-another-process) can repeat the check. |
| Does the take cover the order? | Check the supplier's inventory, intervals and intended pictures. Sample the actual cut. |
| Which result may replace the current one? | The operator checks the request and the edit being replaced. The host must retain the accepted media. |

## Four PIP! entry points

**First brief.** Hand off the [retail campaign](pip.md#change-the-label-again)
to a different folder, preserving the protected Cherry bumper. A fresh
coding agent expected a manifest listing the four outputs, a collect
operation and one check. `import libnothing` failed. The distribution
guide led to `nothing.delivery`. The author used public calls on the
received project with no access to the studio recipe. This was a
technical handoff on one Mac. The [M8 artist session](artist-handoff.md#artist-session)
remains open.

| Entry at 24 fps | Reported frames | Placements | Observed files |
| --- | ---: | ---: | ---: |
| `composition.timeline` | 720 | 49 | 27 |
| `display/composition.timeline` | 144 | 16 | 14 |
| `bumper/composition.timeline` | 144 | 15 | 12 |
| `thumbnail.nothing` | 109 | 1 | 3 |

The cover uses frame 0. Its standalone duration cannot choose that
frame. The master and bumper share the sign-off and seven sounds.
The master and cover share the root font binding. Display and bumper
each bind their own copy. Opening the linked display drawing by itself
reported missing Pip Sans. [Standalone rendering](measurement.md#the-pip-label)
can fail for an alias or silently use a different installed face.

**Remove delivery.** A plain folder copy preserved all 43 files and
all four reports after reopening. The union of the reports contained
37 paths. Collecting those alone would lose three pairs of font origin
and license files. An omitted notice at packing time passed. Losing
a supplied notice in transit failed verification. A second folder can
also contain an unrelated note without invalidating the delivery.

**From the studio.** Rebuilding on dev21 started with 12 drawings
and three indexes from `master.files(drawings=…, timelines=…)`.
Adding the effects and bindings gave 34 byte entries. Nine local
assets supplied the three faces and their notices. All 43 hashes
matched the supplied project. An alternate edit can have its own
canvas. A child actually placed in a parent must meet that parent's
clock, canvas and window requirements. Drawing references retain
their own relative paths.

**From the receiving side.** For the known, trusted retail folder the
author supplied the three indexes as bytes and the rest as local paths.
Here `source` is the original project directory and `destination` and
`moved` are fresh sibling paths. This dev21 example keeps the cover
selection reusable on retry.

```python
from fractions import Fraction
from nothing.delivery import deliver, inspect

members = {p.relative_to(source).as_posix(): p for p in source.rglob("*") if p.is_file()}
indexes = ("composition.timeline", "display/composition.timeline", "bumper/composition.timeline")
files = {name: members.pop(name).read_bytes() for name in indexes}
covers = ("thumbnail.nothing",)
receipt = deliver(destination, files, assets=members, also=covers)
assert set(receipt.entries) == set(indexes + covers)
destination.rename(moved)
receipt.verify(moved)

portrait = inspect(moved / "display")
use, = portrait.uses("../shots/display-double.nothing")
assert use.source_time(18).value == Fraction(30, 24)
```

After the rename, the old portrait report's 14 absolute paths were
stale. A fresh report had the same placements and new paths.
`uses("shots/display-double.nothing")` would miss the leading `../`
in the portrait's definition ID. Always use the opened entry's spelling.

## Two repairs and a lost check

Give the candidate two faults. Omit the bumper's bound file and
supply a malformed cover. The first attempt fails at the bumper
without creating the destination. Restore only the font and repeat
the same call with the **same object** for `also`.

| Supplied once, before the first call | Second attempt on dev21 |
| --- | --- |
| `iter(["thumbnail.nothing"])` | Success. The receipt hashes the bad cover and checks only the three indexes. Even `verify` passes. Opening the cover fails. |
| `("thumbnail.nothing",)` | Fails on the bad cover. The destination is still free. Repairing the cover permits the third attempt. |

A fresh iterator on each attempt would also work. Converting an
already consumed iterator inside the second call cannot recover the
brief. Use `covers = tuple(incoming)` **before the first attempt**.
An independent small project reproduced the failure. A list, tuple
and `UserList` all preserved the check there. The
[maintained case](../../../sdk/python/harness/delivery_pictures.py)
requires both refusals and the successful retry.

## A second operator

The withheld revision replaced only the display's Aileron bytes with
[Grid Sans](../../fixtures/fonts/README.md#nothing-grid-sans) at the same
path. A separate control replaced only the bumper face. The two new
receipts each passed, as did the four opens. Relative input names,
placements and missing-family results held. The original receipt
rejected the changed bytes. The portrait advance went from 301.938
to 291.270. On strict replay all six distinct portrait samples changed
only on the display edit. In the wrong-cut control all six bumper
samples changed instead. Every other requested picture matched.
These disposable substitutions deliberately left the Aileron notices
in place. Matching a hash cannot establish correct attribution.

**After the sender exits.** The recipient kept the two public fields
as trusted data outside the transferred folder. JSON was a local
choice. The SDK supplies no public way to restore the receipt today.

```python
import json

record = json.dumps({"entries": list(receipt.entries), "sha256": dict(receipt.sha256)})
```

| Recipient check | What got through |
| --- | --- |
| Open only the master | Wrong display face, missing notice, damaged cover |
| Open all four entries | Wrong display face and missing notice |
| Compare each recorded digest | A link to identical bytes. The check could run without a compatible reader. |
| Compare hashes and reimplement the entry checks | A linked notice and a linked font passed. Checking `lstat` on each final file caught those two but missed a link at `display/type`. |
| Use the original `receipt.verify` | Rejected the links, changed face, lost notice and damaged cover. It also refused a new unlisted font manifest when every recorded hash still matched. |

The public workaround re-delivered to scratch, compared **both**
fields with the trusted record and called the regenerated receipt's
`verify` on the received folder. It caught the font link but required
a full copy and another preflight. The separate hash and open script
also distinguished A from B in the Blender movie and numbered
deliveries. The three link cases explain why the SDK should own a
single check across processes.

**M13 trial, unavailable on dev21.** Compare one function on trusted
values with the workaround. Keep storage with the caller. A public
receipt constructor would also allow a recipient to construct an
apparently issued result from unchecked values.

```python
# Proposed on dev21, available for internal trials on dev29
from nothing.delivery import verify

expected = json.loads(record)
verify(moved, entries=expected["entries"], sha256=expected["sha256"])
```

The function and `receipt.verify(folder)` use one
implementation, return `None` on success and accept the same
`executable=` override. Check names, digest form, entry membership
and inclusion of all supplied indexes before opening files. Require
the root index. Check every regular member and its resolved path,
then reopen all recorded entries and check fonts and observed inputs.
A caller must still compare the entry list to the brief and protect
the original record. This is a check of trusted local projects by a
single operator. It supplies no authenticity, concurrent write
protection or approval.

## Zero occurrences

The [native reader](../../engine/src/project/composition.rs) retains
definitions outside a crop. Through dev28 the SDK exposed the occurrences
and files but discarded the definition catalog. Two successful deliveries at the
same path gave **equal dev21 Python inspections**.

- The master places `sub` at [6,16) starting at child frame 2. The
  child shows `first.nothing` at [0,12). First also references
  `second.nothing` inside its artwork.
- In A, `second.nothing` has a child timeline row at [12,24). In B,
  repeat `first.nothing` there instead. Only the child index changes.
- Both masters read the same four files and return `()` for
  `uses("second.nothing")`. A has a known definition clipped out of
  this use. B has only an artwork dependency. A typo also returns `()`.
  Removing a required file can prevent the entire open.

This meets [D09's reopening test](domain-ledger.md#d09).
Trial `report.definition_ids` as a read-only set of exact strings from
the **same checked response**. The native `definitions` keys already
distinguish A and B. Opening the child separately changes the question.
Inferring a catalog from paths or firing a second query against a
changing edit can give the wrong answer. The [comparison](../../../sdk/python/harness/delivery_pictures.py)
uses a separate native read on fixed copies as an independent control.

Keep `uses(id)` a filter returning a tuple for string inputs, including
disabled and nested rows. Its members retain `source`, occurrence `path`,
`track`, `enabled`, `start`, `end`, `source_start` and exact
`source_time` on the opened film's clock. A path belongs to that
inspection. Keep inverse lookup local. A supplied snapshot can answer
an offline question about itself. It cannot certify a later revision.

## A valid take with missing pictures

The [Blender replay](../../../sdk/python/experiments/producer_handoff/README.md)
delivered ten pictures at 30 fps as both numbered PNGs and a silent
movie. The 24 fps parent uses `shot.nothing` twice, at [0,6) with
head 0 and [6,12) with head 2. Keeping that path preserved the 98
index bytes. Use `Timeline.replace_source` when all direct rows with
the exact authored path should change on a new timeline. A one-use
edit still requires [isolating its owner](received-artwork.md#isolate-the-return).

**Repeat the earlier edit.** Moving or slipping the return, seeking
out of order and adding a marker required no new Blender launch.
Changing the sail at the same input path, length and modification time
repainted ten pictures. Restoring the original input reused its take.
Two Blender starts produced 20 pictures. Removing unused 1010 or used
1006 failed the supplier inventory. Substituting 1005 for 1006 failed
the digest check. Slip the return to head 3 and the first uncovered
film frame is 11. A direct movie row refused the overrun. A drawing
around either take could legally end in transparency.

**Challenge the duration check.** We used the earlier supplier's red
take to make three more comparisons on dev21. The [small regression](../../../sdk/python/harness/delivery_pictures.py)
uses a plain white card in place of the supplied art.

| Revision | What passes | What a different check catches |
| --- | --- | --- |
| Hide source tick 5, keeping all files | Both fresh receipts, the same structural uses, relative inputs and eight-frame native source extent | Both forms go blank at film frames **4 and 8**. The previous receipt rejects the changed drawing. |
| End the wrapper at tick 9 instead of 10 | All twelve film samples and three repeated requests match the original for both forms | The last sample is at 7/24 s. The exclusive requirement is 8/24 s. The shorter supply ends between them at 9/30 s. |
| Rebuild the full version | The earlier receipt verifies the repair | The prior cut remained available throughout. |

For the gap, play movie ticks [0,5) and [6,10) at their original
times, or place numbered 1006 on tick 4 instead of 5. `uses("take.mp4")`
and `uses("1006.png")` are empty in the respective wrapped cuts.
The inputs still contain the files. An exact source instant, a
presentation interval, complete time coverage and a complete order
are four different tests. A general delivery checker cannot make
every transparent interval an error.

## Retry a producer

Keep [`Source.request`](../../../sdk/python/README.md#ask-for-source-frames-in-any-order)
as an ordered operation on a trusted callable. Validate the full
batch first. An invalid last address starts no callback. For a valid
batch pass local `Fraction` seconds once per requested index, including
repeats. The tuple preserves returned objects. Four requests to a
supplier recycling a single `bytearray` returned four references to
the last picture. Taking `bytes(buffer)` **inside** the producer kept
each result distinct.

**Failure comparison.** Request the proof first, then the remaining
pictures in order. Fail once at wave frame 37 or supplier picture
1008. Keep the same inputs through retry. Counts include the failed
call. They count callbacks, independently of Blender launches.

| Route | 48 drawings, proof 36 | 10 PNGs, proof 1006 | Invalid final index |
| --- | --- | --- | --- |
| One eager batch, retry whole | No tuple returned, 86 calls | No tuple returned, 18 calls | Zero starts |
| Request one at a time, keep the successful prefix | 37 staged, 49 calls | 7 staged, 11 calls | All preceding calls run |
| Validate the order first, then yield one result per request | 37 staged, 49 calls | 7 staged, 11 calls | Zero starts |

The outside iterator named the failing index and retained the cause.
**A direct loop with the same up-front check matched it.** For both
orders the loop rejected a bad tail before any work, stopped after
the cover and continued without repeating it. It preserved the index
and cause for both `OSError` and `StopIteration`. The retry produced
the clean result in 49 and 11 calls respectively. The loop needed
the same order check and one call per result, with the index already
in hand. Distinct output numbers are a requirement of these two jobs.
`Source.request` itself must continue to accept repeats.

This meets the [original removal condition](rings.md#five-internal-trials).
Move [D10](domain-ledger.md#d10) to Local. Keep the cover-first
[wave example](../../../sdk/python/examples/wave_loop.py). Reconsider the
[shared iterator](contracts-01.md#d10) if the direct loop loses a
required recovery or failure identity on another supplier.

**Change the inputs before retry.** Resuming the remaining three PNGs
from the blue take combined red 1001–1007 with blue 1008–1010. The
fresh receipt verified. Both coherent receipts rejected the mix.
On strict replay frames 0–9 were red and 10–11 blue. Starting again
from the full blue take passed the reference check. Keep the input
revision with staged work. Reuse a prefix only when the producer
guarantees it still belongs to this request.

## Which replacement wins?

The [operator replay](../../../sdk/python/experiments/replacement/README.md#watch-the-change)
finished A, C, B. The owner accepted A then C. B passed staging but
arrived late. D stopped after five pictures. Editing EAST to WEST
started no producer. After taking the producer offline the retained A
export matched the original pre-encode digest. This check uses one
operator and distinct retained files.

**One unresolved host failure.** The [headless editor](../../../sdk/python/experiments/producer_handoff/cold_seek.py)
rejected both broken saves. Its parked frame 12 still displayed.
After a cut released the decoder, a first request for 371 failed with
`movie changed after indexing` when the old movie had been overwritten.
Keeping the old movie and pointing the draft at a different broken
candidate preserved that seek. Neither damaged disk project opened
fresh. After repair both sessions advanced to revision 1 and matched
fresh opens. Preserve the entire accepted edit through staging.
[Retention after destructive replacement](../todos/editor.md#live-project-reload-and-damage-tracking)
remains with the host.

## Six decisions

| Contract | Without it | Internal decision | Owner | Vocabulary | Revision and repair | Adjacent changes and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| Author and package | Write the indexes and collect files by hand. | Keep `Timeline.files` and explicit mappings. | Python writer over [P04](../ring-1.md#p04) and [P06](../ring-1.md#p06). | `index` returns one file. `files` bundles supplied data. | Rebuild from the same timeline after fixing a bad child. | Avoid auto-collection. Reopen if required dependencies cannot be enumerated by either author or reader. |
| D48 handoff | Copy the folder and reopen every intended edit. | Retain `deliver`, require reusable extra entries. Trial a recipient check from recorded values. | Optional Python library and native preflight. The caller owns the record. | `also` adds standalone entries. `verify` checks a prior record. | Keep the cover through both refusals and recheck after moving. | Withdraw the new call if a documented route handles fresh-process verification without repacking or duplicating membership checks. |
| D09 inspection | Traverse native JSON or guess from paths. | Keep structural lookup. Trial `definition_ids` in the existing report. | [P07](../ring-1.md#p07) native resolver and Python projection. | `inputs` for files, `uses` for occurrences and `definition_ids` for known keys. | Reopen after a move. Distinguish unknown from clipped, disabled and unavailable. | No offline parser or visibility claim. Drop the field if another same-read public result distinguishes the two catalogs. |
| D10 sampling | Loop over the recipe with an explicit clock. | Keep `Source.request`. Defer a shared iterator. | [P05](../ring-1.md#p05) and trusted producer. | `frames` indexes the local clock. `sample` receives seconds. | Validate before calling. Stage privately and restart on a changed take. | No implicit memoization. Revisit if prevalidated streaming still loses failure identity or a required recovery. |
| D07, D17 production | Use the supplier's ten-file order and presentation times. | Keep numbering, coverage and reuse local. | Producer plus native reader. | State source number, required interval and first uncovered film frame. | Restore the missing file or replace the whole take. | Reopen for a second producer sharing the same diagnostics or a long take that cannot stay available. |
| D08 approval | One operator compares request, current edit and candidate. | Retain explicit selection. | Film owner and host. | Ready, accepted and still readable are separate facts. | Refuse late B, cancel D, preserve A and reopen C. | No SDK watcher or acceptance service. Require the cold seek after overwrite before claiming host recovery. |

## M13 migration and checks

1. **Repair retry.** Require a replayable ordered sequence of string
   names for `also`. Keep lists, tuples and `UserList`. Refuse bare
   strings, binary data, sets, mappings and iterators including sequence
   hybrids before reading them. Follow [M12C](discovery-inputs.md#three-collection-contracts).
   An iterator caller must materialize once outside the retry loop.
   Capture the list once per call. Check all supplied indexes and
   preserve explicit cover order. Require both refusals in the
   [small handoff](../../../sdk/python/harness/delivery_pictures.py) and
   an unread rejected iterator in the writer tests.
2. **Check mappings at the call.** Validate `drawings`, `timelines`,
   `files` and `assets` as mappings. Only optional arguments may use
   `None`. Keep ordinary wrappers. Dev21 silently treated `False` and
   `[]` as absent for optional tables. Nonempty lists could leak
   `AttributeError`. Use `TypeError` naming the argument. Check the
   same captured keys and values that are staged. Preserve fresh
   destinations and the old receipt on failure.
3. **Trial the two missing reads.** Project definition keys from the
   original native reply. Test a clipped definition, hidden dependency,
   disabled row, typo and failed open. Reject non-string IDs instead
   of silently reporting no matches. Never substitute a display label
   for a missing definition. Test the proposed recipient call in a
   second process, including invalid records, omitted index, changed
   member, linked parent directory, new input and corrected retry. Keep
   `receipt.verify` working in the issuing process.
4. **Retest the private build.** Preserve saved files and editor
   imports. No new file format, producer runtime or public release.
   [M12F](library-helpers.md) compares library helpers.

## Repeat the comparisons

Use the [installed harness](../../../sdk/python/harness/README.md) and
the [outside producer instructions](../../../sdk/python/experiments/producer_handoff/README.md#reproduce)
with the private dev21 environment. Only the new consumer cases stay
in the suite. Keep full productions and failed drafts local.

CPython 3.11–3.15 each passed 33 portable cases, 247 package tests
and the signature survey. On 3.13 the combined run passed 67 Python
cases and two Rust motion tests. Seven delivery parity checks and
five replacement controls passed. The six handoff controls already
count in the portable suite. The Blender replay made 252 strict
requests and four exports. The separate gap comparison made 129
requests using the retained red take. Native work used a Mac with
Apple silicon, release Nothing, standalone NCF preview, Blender
5.3.0, FFmpeg 9.0.1 and Pillow 13. These checks establish technical
behavior on that machine.

## M13E results

**18 December 2026 · Python `0.9.9.dev29` and JS `0.9.9-dev.29`.**
Keep the two new reads in the experimental Python delivery module.
The JS authoring subset, native reader and saved formats are unchanged.

**PIP! sender.** Dev28 repeated the [lost check](#two-repairs-and-a-lost-check).
On dev29 the caller can recover the rejected iterator intact. Save
`covers = tuple(incoming)` once. Reusing it exposed the missing bumper
font, then the malformed cover. Neither failure occupied the destination.
After repair the four entries and all 43 hashes matched the supplied
production. The [small handoff](../../../sdk/python/harness/delivery_pictures.py)
keeps this sequence. The [writer tests](../../../sdk/python/tests/test_delivery.py)
also keep repeated covers in the order supplied, after all indexes in
filename order. `files`, `assets`, `drawings` and `timelines` now require
mappings. A false-valued wrapper still contributes all its members.
Only optional tables accept `None`.

**Recipient.** A separate coding agent used the dev21 receipt fields
on the installed dev29 wheel. Four checks passed and twelve refused as
expected after the sender exited. A moved delivery and a repaired copy
passed. Removing an index from the record, linking a font directory,
losing a notice or introducing an unrecorded manifest failed. Even a
new digest for a broken cover failed when Nothing opened it. The directory
link error names the first affected member. Check its parents too.

The wrong bumper passed four structural opens covering 81 placements.
Both the original and revised display records rejected it. Replacing
only the display face changed all six display samples and preserved
every other sample. Replacing the bumper face changed only the six
bumper samples. Keep both trusted fields outside the candidate. The
[installed example](../../../sdk/python/README.md#receive-an-edit-in-another-process)
also recovered the second in-point at 96 after moving a five-second
movie with Rec. 709 tags. The recipient still checks the requested cover
list and the supplier checks the complete take. Cross-machine review remains with [M8](artist-handoff.md#artist-session).

**Definitions.** The [two children](#zero-occurrences) had the same
absolute inputs and placements at one path. Only A reported
`"second.nothing" in report.definition_ids`. The frozen set comes
from the same Nothing response. Missing or unknown placement IDs fail the
open. A display label cannot stand in for a definition.
`uses` still returns `()` for an unknown string and now refuses
non-strings. The [two Station searches](../../../sdk/python/experiments/station_recut/lookup.py)
no longer need a second catalog. All six Station edits and three
lookup cases passed, including the unused Mist Cuts cover, missing
footage and a disabled overlay.

Across the tracked Nothing example indexes and thumbnails, dev28 and dev29
returned identical clocks, input lists, missing families and 87
placements on 26 entries. Both refused the Aperture and Recorder
thumbnails on this CLI build without OpenUSD. Repeated native calls
named different meshes first but reported the same missing SDK.

**External replacement.** The [Blender replay](../../../sdk/python/experiments/producer_handoff/README.md#reproduce)
made two launches, 20 pictures, 252 strict requests and four exports.
A's record rejected B in both formats after the move. The
four pre-encode digests matched M12E. Moving, slipping, changing a
note and restoring A needed no new render from Blender.

The separate 129-request comparison repeated the [gap at 4 and 8](#a-valid-take-with-missing-pictures)
and the indistinguishable short take. A resumed red and blue sequence
passed its own receipt and failed both coherent records. Both callback
failures recovered with the existing producer loop. The [operator](#which-replacement-wins)
accepted A and C, refused late B and stopped D after five pictures.
The editor still lost the cold seek at 371 after an overwrite. Keeping
the accepted movie at its original path preserved that seek. Both
repaired sessions matched fresh opens. Keep coverage, selection and
media retention with their existing owners.

**Verification and rollback.** CPython 3.11–3.15 each passed 294
package tests, 39 portable cases and four paired cases. The survey
found 36 exports and 149 distinct callables. On 3.13 with Apple silicon,
the combined harness passed 79 cases including the portable
set, two Rust motion tests, 73 native parity checks and 88 example
checks. Strict mypy passed for the installed caller and package. The
staged JS package passed strict TypeScript and 27 tests. The
[18 authoring cases](authoring-review.md) and the precision regression
passed. Each writer reproduced its own 61 dev28 inputs.
The comparison used [private dev28](measurement.md#m13d-results) and its
matching callers. The [delivery tests](../../../sdk/python/tests/test_delivery.py)
exercise cover retries and recipient checks. On rollback, keep cover
tuples and recheck each requested entry against the brief.
Retain dev20 separately for the artist handoff.

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `e9f9bb12cc41a5e2f031460f7e802f409860563733e27a8491edda9251e97c30` |
| Python source archive | `496a863805573e6a884f0f5011741a9c9ff64befa986bd6d7847a123e9520233` |
| Staged JS authoring package | `a97f40d87872779689a98a0d3993e124ab6a136e0edcfcc640922efb6a23c6bd` |
