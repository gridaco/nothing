# Can the artist close Blender?

**M10B · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Run the comparison](../../../sdk/python/experiments/producer_handoff/README.md)
· [Brief](comparison-briefs.md#a-replacement-from-outside-the-film)
· [Timed source proposal](../rfcs/0015-scripted-sources.md#the-timed-source-contract)

**Yes, for a complete delivered take.** The artist handed off ten pictures
of a sailboat passing a lighthouse. The film used the same drawing twice.
Both a silent movie and numbered stills survived retiming the return,
changing the sail, moving the project and reopening the original with
the producer offline. The producer staged and retained the results. The
current wheel was sufficient for the cut.

**One host failure remains.** After a rejected overwrite, the native
editor could show its parked picture and still fail the next uncached
seek. [Keep accepted media available](#after-a-rejected-reload) while
a new take is under review.

## What the recipient expected

Separate coding agents supplied the Blender scene and received the cut
on one Mac. The recipient used the installed help and metadata. Before
opening the package it predicted all twelve pictures correctly. After
the first draft we disclosed the move, slips and missing files. The
supplier received the sail change after delivering the red take. This
was a technical trial. The [artist session](artist-handoff.md#artist-session)
remains pending.

The recipient first tried importing the distribution name. The guide
gave `import nothing`. Searching for “replace source” led to changing both
paths in the index. A nested timeline at 30 fps failed the 24 fps parent
clock check. A Python callback could answer requests but could not take
the place of a frozen drawing in a project.

The successful [recipe](../../../sdk/python/experiments/producer_handoff/edit.py)
kept `shot.nothing`. Put the movie inside that drawing for ten 30 fps
frames, or use ten one-frame sequences each painted with one PNG.
Switching formats or takes preserved the slate's 98 index bytes.
The movie delivery used three files. The numbered delivery used twelve.

## Which picture plays

The first six frames always showed 1001, 1002, 1003, 1004, 1006 and 1007.
The [replay](../../../sdk/python/experiments/producer_handoff/replay.py)
checked that first cut and the original return before trying any changes.

| Return at 24 fps | Pictures in order on both routes |
| --- | --- |
| [6,12), in 2 | 1003, 1004, 1006, 1007, 1008, 1009 |
| [9,15), in 2 | Same six after three deliberately empty frames |
| [6,12), in 1 | 1002, 1003, 1004, 1006, 1007, 1008 |
| [6,12), in 3 | 1004, 1006, 1007, 1008, 1009, black |

At film frames 2 and 6 the source time is 2/24 s, halfway between
drawing frames 2 and 3. Both display 1003. An [exact occurrence query](editorial-timing.md#find-the-affected-pictures)
at that picture's **start**, 2/30 s, finds neither. For constant-rate
pictures use the containing presentation interval. Keep exact times
until that decision. A fresh seek at 11, 2, 6, 0, 5, 9, 2 matched the
forward pictures, including the repeated 2.

**The first uncovered picture was film frame 11.** The recipient
predicted that both wrappers would pass delivery even at in-point 3.
They did. Their clock stopped at 10/30 s, exactly when the last sample
was requested. A direct movie placement correctly refused [3,9) against
[0,8). A drawing can intentionally go transparent. The author checks
the promised coverage of this take before delivery. Report the use,
required interval, available interval and first uncovered film frame.

## What ran again

The [producer](../../../sdk/python/experiments/producer_handoff/shoot.py)
captured the recipe and color bytes. A request digest also included
the Blender and FFmpeg executables and the packaging script. The cache
was scoped to this trusted producer and fixed installation. On a hit
the operator rechecked the stored manifest, pictures, movie and timestamps.
The Python column counts calls to a separate address probe using the
installed Source. Playback did not call it.

| Request | Python samples | Blender starts | Pictures rendered by Blender |
| --- | ---: | ---: | ---: |
| Red take, two uses | 12 | 1 | 10 |
| Seek in mixed order | 7 | 0 | 0 |
| Move the return | 12 | 0 | 0 |
| Slip the return | 12 | 0 | 0 |
| Add a review marker | 12 | 0 | 0 |
| Blue sail at the same input path | 12 | 1 | 10 |
| Restore the original input | 0 | 0 | 0 |

The color file kept its path, byte length and modification time.
All ten pictures changed. Restoring the old contents retrieved the first
take. The counters cover the controlled replay, excluding supplier proofs,
native decoding and review renders. A stateful callback returned four
different serials for four requests including three for the same instant.
Caching that function by time would change its answer.

A separate one-picture Blender proof of blue 1006 matched the full blue
take pixel for pixel. The files differed in date and timing metadata.
Use a request digest to decide whether to recompute, a file digest to
verify a handoff and the decoded result to compare pictures. None grants
permission to replace a film.

## Losing a file

The original movie occupied 166,148 bytes. The ten delivered PNGs used
2,897,188 bytes, of which the eight distinct pictures in this edit used
2,317,588. Keeping only those eight violates this order. These are file
sizes for this run. Long-take memory limits and eviction remain untested.

- The producer required 1001–1010 from the order. It detected missing
  1010 even though no placement samples it. Missing 1006 would affect
  frames 4 and 8. Both omissions blocked staging. The recipient restored
  each in turn and verified all twelve files against the original.
- A second 1009 can conceal a missing 1010 in a simple count. The
  inventory reported both paths, the gap and any unexpected numbers.
  Substituting a valid 1005 for 1006 passed the number check and failed
  the recorded digest. A first delivery of mislabeled art without a
  trusted reference still needs review.
- Moving the producer tree away and relocating the deliveries left both
  revisions usable. Fresh checks and exports repeated the twelve pictures
  of each revision on each route. The [separate J15 replay](../../../sdk/python/experiments/replacement/README.md#watch-the-change)
  again approved A then C, refused late B and stopped D after five
  pictures. The label edit launched no producer. Re-exported A matched
  its original pre-encode pixels.

## After a rejected reload

A [separate headless editor test](../../../sdk/python/experiments/producer_handoff/cold_seek.py)
parked on frame 12 of a 384-frame linked movie. Both malformed saves
failed reload. Inspection, revision 0 and the cached parked picture
survived. Showing a card at 384 released the original movie handle,
confirmed on the editor process with `lsof`. We then requested 371 for
the first time in that session.

| Bad save on a scratch copy | Result at 371 |
| --- | --- |
| Overwrite the accepted movie with invalid bytes | Render failed with `movie changed after indexing`. The old path could no longer supply the accepted picture. |
| Retain the old movie and point the drawing at a separate broken candidate | The accepted decoder reopened the old movie. All ten sampled pixels matched the clean baseline. |

Both deliberately broken disk projects failed a fresh open. Retaining
the old movie protects a running session only while it can still resolve
the old link. Keep the entire accepted edit intact until the replacement
has passed staging. After repair both sessions advanced to revision 1
and matched fresh opens at 12 and 371. The [host obligation](../todos/editor.md#live-project-reload-and-damage-tracking)
remains open for destructive overwrites. No editor code changed.

## Six decisions

| Job | Best ordinary route | Ship and owner | Name and use | Adjacent changes and reopening test |
| --- | --- | --- | --- | --- |
| [D07](domain-ledger.md#d07), [D17](domain-ledger.md#d17) | Supplier inventory, one drawing and either delivery. | Keep a producer recipe. | The recipient searched for “image sequence” and “relink”. Show the still and movie routes together. | Revisit a shared inventory check if another supplier repeats the diagnostics. A long sequence may justify a compact reference before a general cache. |
| [D09](domain-ledger.md#d09), [D48](domain-ledger.md#d48) | Keep exact placement seconds, check the requested interval and verify the delivery. | Retain checked delivery in trial. The author states whether every sample needs picture. | Distinguish finding a source instant from finding displayed frames. Show the first uncovered frame. | In M11 compare caller-supplied coverage across another kind of contractual shot. Keep intentionally transparent sequences valid. |
| [D10](domain-ledger.md#d10) | Request the proof explicitly and rerun the known producer. | No shared retry or iterator justified here. | Ordered requests can repeat. “Cache” would imply safe reuse of arbitrary functions. | Reopen for another producer that must resume after a partial bake. This test used rendered images, leaving the earlier drawing trial separate. |
| [D08](domain-ledger.md#d08) | Stage distinct takes and explicitly choose the accepted edit. | The operator owns approval. The host owns live retention. | Distinguish ready, accepted and available at the next seek. | Keep the destructive overwrite case as the host regression. Reconsider retention when 371 survives without producer intervention. |

## Verification

CPython 3.13.11, dev20, Blender 5.3 Cycles CPU, Pillow 13, FFmpeg 9.0.1
and release N4 on Apple M4 Pro with Metal. Six handoff tests, five
replacement tests and 246 existing SDK tests passed. The replay made
252 strict frame requests and four exports. Each export matched its
ordered native RGBA digest. A separate reopen of the recipient's own
eight drafts matched all 102 frames of the corresponding controls,
including the deliberate gap and the unexpected black ending.

The first raw PNG comparison differed by one channel level on some
pixels. Each 30 fps native sample was matched against **all ten** supplier
pictures. Its mean channel error had to be less than half the next best
match. For PNGs we also required an absolute difference of at most one
per channel. Every 24 fps cut and seek then had to match its own native
reference exactly. H.264 is lossy. This comparison establishes picture
selection on this machine. It does not certify cross-format color parity,
general input discovery, process crashes or concurrent writers.
