# Fifteen jobs for an animation SDK

[Review set 01](README.md) · [Evidence](sources.md) · [Collection doctrine](doctrine.md)

All jobs below are revision 1. Each starts fresh unless it names an earlier
input. Frame numbers start at zero. Intervals include the start and exclude
the end. Coordinates are in drawing units, with positive y down. The checks
describe what a recipient would accept. They make no claim of SDK support.

## J01 Supply a chart for tomorrow's cut

A researcher has a blank canvas and three counts in order, North 12, East 8,
West 16. Give the editor one transparent 640 × 360 still with three labeled
vertical bars, a common baseline and ten pixels per count. Show the counts.

**Check** the three heights are 120, 80 and 160 pixels. The numbers must
stay legible over the editor's dark background (`#101820`). A single flat
image is enough. The researcher has no film project and wants no follow-up work.

[S01](sources.md#s01)

## J02 Hand the same chart to a designer

Start with the [same data and visual brief](#j01-supply-a-chart-for-tomorrows-cut).
This time the designer needs an editable NCF drawing. Only the drawing and
its declared assets travel to the designer's machine.

**Check** the initial chart against J01. After reopening, the designer can
change East to Central as text and recolor only the middle bar. Its height,
count and neighbors stay intact. The designer can move one number without
moving its bar. It is fine to discard the connection to the original data.

[S01](sources.md#s01)

## J03 Draw one instant of a moving wave

A creative coder wants a two-second loop for an editor. At 24 fps, draw 16
dots along a sine wave, spaced one sixteenth of a cycle apart. Advance the
phase by one cycle across 48 frames. The first dot starts at y = 100 and
moves down with amplitude 40. The editor often wants a cover before playback.

**Check** requests for frames 36, 0, 12 and 36 yield first-dot centers at
60, 100, 140 and 60. At frame 0 the fifth dot is at 140. Frame 47 advances
straight to frame 0 without an extra held endpoint. Pictures alone suffice.
The coder can replace the formula and request another cover.

[S02](sources.md#s02)

## J04 Delay one beat of an editable title

A motion designer makes a 48-frame title at 24 fps. Fade in “FIELD” from
zero opacity at frame 0 to full at 8. “NOTES” enters from 6 to 14. Both
fade out together from 40 to 46. All fades are linear.

**Revision** asks the receiving editor to delay just the second entrance
by two frames and change “NOTES” to “GUIDE” after reopening the scene.

**Check** at frame 10 the second opacity changes from 50% to 25%. The first
word is already solid. At frame 43 both are at 50% in both versions. The
cut, text editability and independent timing survive. The original author's
cue names need not travel.

[S03](sources.md#s03)

## J05 Keep a pointer moving and a pin still

An explainer author draws a box with its left edge at x = 40. The right
edge moves linearly from x = 120 at frame 8 to 180 at frame 20. A pointer
tracks the middle of that edge. At frame 8 the author stamps a pin there
as a permanent reference. All three share the same horizontal centerline.

**Check** at frame 14 the pointer is at 150 and the pin at 120. Revise
the final edge to 220. The pointer now reaches 170 at frame 14 and 220 at
20. The pin stays at 120. Seeking back to 8 changes no authored values.
The relationship must survive in the author's working material. A movie
is enough for the viewer.

[S04](sources.md#s04)

## J06 Recolor both appearances of one arrow

An assistant opens a copy of [Route Card](../../examples/route-card/README.md).
Replace the arrow's upper paint from `#F9DE6680` to `#F5B8FF80` everywhere.

**Check** frames 30 and 60 show the same revised arrow over the map.
Only the color token changes in the saved route. The lower paint, comments,
formatting and entire timeline survive. A repeat produces no source diff.

**Conflict** occurs if a colleague changes the route after the assistant
reads it. Preserve the newer file and identify the conflict. The assistant
must be able to reopen it and apply the color deliberately.

[S05](sources.md#s05)

## J07 Recolor only the return trip

Begin with the untouched [J06 film](#j06-recolor-both-appearances-of-one-arrow)
and the same new paint. The director now wants a separate editable version
for the second appearance. Future route changes on the original should
reach only the first appearance.

**Check** frame 30 keeps the old color and 60 gets the new one. Both rows
retain their intervals and source offsets. In the original route, move the
third point from (308, 211) to (308, 164). Only the first waypoint moves.
Reopen the film and edit the second arrow independently. A separate drawing
and a changed reference are acceptable. Flattening the second shot loses
the requested edit.

[S05](sources.md#s05) · [S06](sources.md#s06)

## J08 Deliver a hundred personalized videos

A producer has an approved title project with one replaceable line and
100 rows with unique delivery IDs. Two rows share a name. Produce one
movie per ID without a manual edit or export per row. Recipients need
movies only. Keep the original template intact.

**Check** match every output to its row, including both namesakes. Compare
the opening, line and closing pictures before compression. Only the intended
line may differ. Correct one name, reorder the table and redeliver that ID
without replacing the other 99 files.

**Failure variation** gives two rows the same ID. Identify both rows before
one delivery can overwrite another.

[S07](sources.md#s07)

## J09 Keep a local adjustment through a rebuild

A designer generates a row of three station badges, A, B and C, from one
design. An editor nudges B's label six units up. The designer inserts X
first, reorders the row to X, C, A, B and changes the common border.

**Check** each badge gets the new border. Only B keeps the six-unit offset
relative to its new position. Hide B for a shot and bring it back. Its
adjustment should return. Resetting B restores its normal alignment.

**Failure variation** starts before the reset. Remove B permanently. Surface
the unmatched adjustment so the editor can discard or reassign it. The
editor needs these explicit adjustments preserved. Arbitrary changes to
generated artwork are outside this brief.

[S08](sources.md#s08)

## J10 Add a view to a turning head

A rigger has nine views at turn and pitch values −1, 0 and 1, shared across
face, ear, fringe and back hair. Interpolate bilinearly between neighboring
views. Upper right is (+1, +1). Blink is independent. Hand over a scene
and media that another artist can revise without the generator.

**Check** move one upper-right cheek point by (+8, −8). The other eight
drawings stay fixed. At (½, ½) the contribution is (+2, −2), including
during a blink. Blink still contributes once.

**Handoff** insert an interpolated turn column at ¼ without changing the
motion. Correct the top ear there. Another artist edits the fringe and
leaves a note. Reopen and move the column to ⅓. Preserve both corrections
and the note. Compare the affected drawings. Other body movement may still
depend directly on turn.

**Transfer check** repeat on a folding map. Two creases drive paper, route
and shadow. Preserve a route correction and another artist's shadow edit
through the same move. The beacon stays independent. Missing drawings
must be identified before changing either source.

[S09](sources.md#s09)

## J11 Repair a dangling token after a redraw

A token hangs from a painted zipper. An artist edits the fabric's lean pose
after handoff. The ring separates from the zipper even though the scene
still plays. A second artist receives only the saved drawing and media.
Restore contact while keeping the independent swing, shadow and offsets.

**Check** in common local coordinates, the contact is (3, 6) in a triangle
with corners (0, 0), (12, 0), (0, 12). At full lean the last corner becomes
(−3, 8). For a stationary follower the additional correction at lean 0, ½
and 1 is (0, 0), (−0.75, −1) and (−1.5, −2). Reopen and repair again.
The second repair leaves the file byte-identical.

**Failure variation** makes the original triangle ambiguous. Preserve the
file and tell the artist which contact needs identifying again.

[S10](sources.md#s10)

## J12 Inspect the swing inside a trimmed shot

An animator needs a numerical angle for a hanging bob at the first frame
of a trimmed shot. In the 24 fps [motion study](sources.md#s11), the support
jumps 24 units right at frame 1 and holds. The shot starts at source frame
24. The reviewer wants to inspect it without playing the lead-in by hand.

**Check** read the first angle straight from a fresh open of the cut. Open
the full source to inspect frames 4, 1 and 24, including the trimmed lead-in.
Expect approximately +2.290°, −4.346°, +28.648° and
+2.290° respectively, within 0.002°. The visible swing agrees with playing
from the beginning. A picture alone cannot supply the requested reading.

**Revision** starts the support already 24 units right and holds it there.
The position at 24 is identical. With no previous impulse the angle is zero.

[S11](sources.md#s11)

## J13 Find every cut that shows a drawing

Before approving a change, an editor needs every top-level frame in
[Mist Cuts](../../examples/mist-cuts/README.md) that shows frame 36 of
`motion.nothing`. Include the route through each nested edit. A read-only
list is sufficient. Use the written timing, even without access to the
footage or a display.

**Check** find 72 through Passage and Inserts, 126 and 186 through Passage's
own use, and 234 directly. Count the boundary at 72 once. In a separate
copy slip the second Passage from 36 to 24. The answer becomes 72, 126,
144, 198 and 234. Nothing in the project changes during either inspection.

[S12](sources.md#s12)

## J14 Replace a slate with two cuts of a Blender render

An editor has a 24 fps film. One placeholder occupies [0, 6) and [6, 12)
on the same track. The second use starts two film frames into the source.
An outside artist supplies ten distinguishable pictures numbered 1001–1010
at a constant 30 fps, starting at time zero. Accept a movie if it preserves
their timing. The artist should need no knowledge of the film's drawings.

**Check** after replacement and a fresh open with Blender closed, film
frames 0 through 11 show pictures **1001, 1002, 1003, 1004, 1006, 1007,
1003, 1004, 1006, 1007, 1008, 1009**. Seek 11, 2, 6, 0, 5, 9, 2. Each
picture matches its forward counterpart. Keep the timeline byte-identical.
For another delivery, omit numbered picture 1006 before packaging. Identify
the missing input and leave the previous complete result playable.

[S13](sources.md#s13) · [S14](sources.md#s14)

## J15 Finish a film while a replacement is in flight

A director cuts a 24 fps film with a 48-frame editable title, the two
[J14](#j14-replace-a-slate-with-two-cuts-of-a-blender-render) uses shifted
to [48, 54) and [54, 60), then a 12-frame end card. An editable station
label overlays only [54, 60). The artist supplies version A with striped
walls. Export A with the label “EAST” and keep its inputs for a repeat delivery.

**Revision** change only the label to “WEST”. Frames 50 and 54 share source
picture 1003 but only 54 has the label. The producer's record should show zero new
outside renders for that revision. Change the texture at the same path
to dots and request B. Before it finishes, change it to checks and request
C. Approve C first. Let B finish last.

**Check** reopen without the producer. Inspect 47/48, 53/54 and 59/60.
Both uses show checks. Only the return has “WEST”. Title and cuts remain
editable. Repeat the original delivery with stripes and “EAST” while C
stays active. Cancel another refresh halfway through. C remains playable.
A delivery explicitly requiring the cancelled result must report that it
is unavailable.

[S13](sources.md#s13) · [S15](sources.md#s15)
