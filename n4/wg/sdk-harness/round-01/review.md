# Review before revision

[First attempts](README.md) · [Revealed briefs](../reserve.md) · [How we judge a route](../doctrine.md#compare-fairly)

The five designs were recorded together on 15 December 2026 before
the two reserved briefs were disclosed. A separate reviewer tried both jobs
against the facilities described in that snapshot. This is an internal
design review. The baseline experiments below used ordinary tools.
Neither constitutes use of an installed new SDK.

## What was available on first contact?

Read **met** as a credible route using facilities and dependencies already
named in that draft. **Partial** identifies the step the author would
have to add. Repeat the comparison with the same outside tools available
to everyone before interpreting the result.

| Initial attempt | H01 · Find and restore a reading pause | H02 · Deliver two sheets of camera views |
| --- | --- | --- |
| [Values](values.md) | **Partial.** The author can keep decisions and construct a new cut. The draft gives no access to the pixels of the original recording. | **Partial.** Grouping by moment works. A rendered page offers no guarantee of a byte-preserving raster copy. |
| [Objects](objects.md) | **Met.** Place the full source on a 30 fps film, compare neighboring pixel maps outside the clock, then build another film from the surviving ranges. | **Met through an outside tool.** J14 already brings FFmpeg. Feed a lossless tiling operation the verified views in reversed row order. No object API participates. |
| [Performance](performance.md) | **Met.** Wrap the recording in a one-row film. Index its take, compare successive RGBA maps, then record the new cut. Charge for the wrapper and pixel access. | **Partial.** The movie path encodes an ordered sequence. It lacks a lossless operation to assemble views at one instant. |
| [Session](session.md) | **Met conditionally.** In a preview, cover the clock with an opaque shape. Check whether successive pixel differences are empty. Discard the preview and cut the uncovered source. This assumes the preview accepts an overlay. | **Partial.** Comparing host pictures does not supply a native-size raster copy. A PNG export alone gives no way to place the inputs. |
| [Requests](requests.md) | **Partial.** A producer can return numbers or a numbered sequence. It needs a decoder for the recording first. | **Met through Pillow.** Handle each moment independently with J01's image library. The protocol adds little to a one-off. |

**Counterargument.** Counting a library just because an author happened
to mention it rewards arbitrary choices. Give every approach the same
decoder, ordinary Python and Pillow. All five can then finish both jobs.
The missing capabilities in the table explain extra work at the stated
boundary. They establish no need for a pause detector or a quilt primitive.

## H01 · A mask for analysis can disappear at delivery

Keep the original movie, the detected source intervals and two independent
removal choices. The analysis picture may exclude the clock. The delivered
picture must include it. In the synthetic test the clock occupied the top
32 rows. Decode at source rate. Each picture below is a list of byte rows.

```python
def spans(pictures, restored=()):
    # Each picture is a list of rows. Reserve the top 32 rows for the clock.
    previous, kept, runs = None, [], []
    for f, picture in enumerate(pictures):
        key = picture[32:]
        if key == previous:
            if not runs or runs[-1][1] != f:
                runs.append([f, f])
            runs[-1][1] = f + 1
        else:
            kept.append(f)
        previous = key
    for a, b in restored:
        if [a, b] not in runs:
            raise ValueError((a, b))
        kept.extend(range(a, b))
    return runs, sorted(kept)

def cut(source_frames):
    rows = ["#timeline 0.9", "composition fps 30/1 size 128x96"]
    start = 0
    while start < len(source_frames):
        stop = start + 1
        while stop < len(source_frames) and source_frames[stop] == source_frames[stop-1] + 1:
            stop += 1
        rows.append(f"[{start},{stop}) V1 lesson.mp4 in {source_frames[start]}")
        start = stop
    return "\n".join(rows) + "\n"
```

**Observed.** We generated a silent 128 × 96 lesson with a changing binary
frame number above a second binary pattern. Comparing decoded bodies found
[30, 90) and [120, 165) in the 180 pictures. For the first cut the source
spans were [0, 30), [90, 120), [165, 180). Restoring only [120, 165)
produced [0, 30), [90, 180). N4 accepted both index files. We rendered
every frame with the release CLI in strict mode on an M4 Pro using Metal
and checked the visible clock and body in every output. Output 60 showed
165 in the 75-frame cut and 120 in the 120-frame cut. The original movie's
digest was unchanged.

This checks the exact-repeat lesson. Real recordings can have compression
noise. A tolerance for deciding whether a teacher stopped drawing would
need separate evidence. The small control retains all frames in memory.

## H02 · An index is meaningful in its own dimension

The input comprises two moments and 66 views at each moment. A single
ordered stream of 132 pictures loses information unless it preserves
both coordinates. The display's aspect string is supplied by the brief.

```python
from PIL import Image

def sheet(moment, records):
    slots = {}
    for f, v, picture in records:
        if f != moment:
            continue
        if v not in range(66) or v in slots or picture.size != (372, 682):
            raise ValueError((f, v))
        slots[v] = picture
    missing = set(range(66)) - slots.keys()
    if missing:
        raise ValueError([(moment, v) for v in sorted(missing)])
    out = Image.new("RGB", (4092, 4092))
    for v, picture in slots.items():
        row, col = divmod(v, 11)
        out.paste(picture, (372*col, 682*(5-row)))
    return f"{moment}_qs11x6a0.5625.png", out
```

**Observed.** We shuffled synthetic opaque RGB images for moments 13 and
24. The colors encoded both indices. Two asymmetric marks detected flips.
We wrote both PNGs, reopened them and compared all 132 tile crops byte
for byte with their expected original patterns. The origins of views
10, 11 and 65 were (3720, 3410), (0, 2728) and (3720, 0). With (24, 11)
withheld the routine reported exactly that pair. The first sheet's digest
was unchanged. No optical display or calibration was tested.

## Where the first assessments disagree

These corrections apply uniformly. The drafts remain available with their
authors' original judgments. Each row distinguishes delivery, revision
and a consequential limitation. The five first drafts contain the detailed
assessment for every job.

| Job | First review across the five |
| --- | --- |
| J01–02 | All explain a still and separate editable owners. Requests needs the author to understand NCF. Session needs a host even for a still. Neither cost is visible in a one-line export. |
| J03 | All explain the cover. Performance computes 768 dots to answer the first request. The direct function computes 16. These are counts of authored operations, not timing measurements. |
| J04–05 | All explain the specified edits. In Values and Requests the pointer relationship can live entirely in the recipe. The viewer needs only a movie. Treating a live attachment in the exported file as mandatory changes J05. |
| J06–07 | Objects, Performance and Session describe a cooperating writer and a conflict check. Values and Requests rely on unique bytes and lack safe write authority. The independent copy works more broadly because the editor controls a fresh destination. |
| J08 | The five routes assume a reusable table or materialize it. A single-pass iterator would be exhausted by preflight in Values, Session and Requests. Duplicate detection alone cannot establish successful delivery. |
| J09 | Four drafts require an external offset table. Session reads a displacement from a fixed baseline. Moving that baseline later could misclassify a design change as an artist edit. Only named offsets are in scope. |
| J10 | **Partial in all five.** Each can explain the midpoint. None establishes complete grid membership after another artist edits the received file. Replaying a path can miss an entire unvisited drawing. |
| J11 | **Partial in all five.** The displacement is known. Responsibility for replacing an existing correction and recognizing an ambiguous contact remains unresolved. |
| J12 | Three different verdicts depend on the same missing numerical read. Without an evaluator exposing the draft motion angle, all are blocked on the native answer. With it, each must still map the trimmed use and preserve the input history. Values starts with a resolved source. Requests leaves the inspector to another party. |
| J13 | All give a timing-only route. Python can read and walk these matching-rate indices without loading a renderer. An implementation doing more would need to justify the dependency. |
| J14 | Repeating the same wrong frame deterministically can pass a seek comparison. Verify the source picture numbers independently. The Objects packaging example failed native admission in a local check below. |
| J15 | Every route needs an authority that can approve and retain a version. Values omits it. Objects, Performance and Session borrow an operator. Requests shows a host accepting PNG folders. Those folders already exist, so that sketch does not pin a texture before a Blender launch or demonstrate overlapping renders. |

### What ran besides the two reserved jobs

- Python 3.9 with Pillow generated the J01 control from Requests. Its
  transparent image had bars 120, 80 and 160 pixels tall. We did not test
  readability with recipients.
- Python 3.13 produced the J02 chart and J04 title with the Requests XML
  fragments and plain input containers. Both passed native `n4 check`.
  We did not verify recipient edits or visual parity. Small calculations
  and failure branches were exercised separately from the proposed APIs.
- On macOS 26.6 with FFmpeg 9.0.1, the Objects J14 encoding of ten
  160 × 96 RGB test inputs passed the fragment's size and time checks.
  The existing release CLI rejected the staged movie with
  `incomplete_source_color`. Transfer and primaries were absent. That
  changes this route to **partial**. The same symptom arose during H01.
  Explicit frame and encoder color metadata allowed the H01 trial to run.
  This establishes profile admission only.

The two reserved jobs are now ordinary evidence. The next comparison
must draw fresh material for a blind check.
