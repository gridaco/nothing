# UI Assembly

Nothing’s first perspective-camera demo follows a set of routes into a junction.
The three shots run for 3.75 seconds at 24 fps. From `runtime/`, open
`just editor examples/ui-assembly` and play from frame 0.

| Frames | Camera | What to watch |
| --- | --- | --- |
| 0–23 | `strand-detail` | A close-up opens on SQ-014 as its stroke draws around the first bend. |
| 24–57 | `travel` | A wider tracking shot reveals the other routes drawing toward the junction. |
| 58–89 | `junction-detail` | A locked close-up pulls focus from the incoming strokes onto the SEQ / 01 label, then holds for 10 frames. |

The routes use straight runs, 45° diagonals, and circular bends of radius 32.
Each label attaches to the start of its route and follows the tangent there.
All three cameras see the same 55° tilted plane. The staggered stroke trims continue across both cuts.
To isolate the last focus pull, select `junction-detail` and scrub from frame 58
to 80. Change its final `focus-distance` from 536 to 399 and compare the label
at frame 80. Set `f-stop` to 0 to see the same framing through a pinhole.
[Scene](main.nothing)

The shapes, copy, and motion are original NCF artwork released under
[CC0](../../LICENSES/CC0-1.0.txt). The route IDs and sequence label use installed Menlo.
The opening of *Introducing Linear Releases* inspired the converging routes and
shallow focus. [Reference shot](https://launchscene.app/v/linear-releases?play=1&s=1)
