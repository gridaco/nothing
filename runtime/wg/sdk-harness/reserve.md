# Reserved jobs for the first comparison

Open after recording the first competing sketches. Try each unchanged
before revising it. Record what was missing, even if a small change helps.
The source notes describe independent work. The briefs and checks below
are adaptations for design review. Neither workflow was run here.

## H01

**Shorten a screen recording while keeping a reading pause** · r1

A teacher recorded a silent drawing lesson. A clock ticks in one corner
while the teacher waits for a tool, then again while pupils read the result.
Find the pauses from the picture outside the clock. Give the teacher a
shorter cut to review and let them restore the reading time independently.
The original recording must stay intact.

Use 180 frames at 30 fps, numbered from zero. Outside the clock, only
frames 30–89 and 120–164 repeat the previous picture. All ranges here
include both ends. First remove both runs without padding. The 75 remaining
frames should jump from source 29 to 90 and from 119 to 165. Restore only
the second run. The result now lasts four seconds and frame 60 shows
source frame 120, including its clock. A rendered copy is fine if the
teacher can still revise those choices.

**Source.** The [Video Pause Remover author's demonstration](https://github.com/shihanqu/video-pause-remover)
reports shortening a 52-second recording to 29 seconds. The tool supports
ignoring regions and overriding individual cuts. The lesson and precise
frame boundaries are our own test.

## H02

**Package two moments for a light field display** · r1

A gallery technician receives 66 camera views of each of two animation
frames. Files arrive in arbitrary order, each marked with its frame and
view number. The technician needs one tiled PNG per moment for a Looking
Glass Go exhibit. The display software handles calibration. The gallery
can discard the scene and camera controls.

Use opaque 372 × 682 pixel images. Number the views from 0 on the left
through 65 on the right. Each 4092 × 4092 sheet must retain all 66 original
pictures from one moment. Read each row left to right, starting at the
bottom. Check that view 10 ends the bottom row, 11 begins the next and
65 occupies the top right. Both names must end in `_qs11x6a0.5625.png`.
Withhold view 11 from the second moment. Identify the missing pair and
keep the first sheet usable. Borrowing from the first moment fails.

**Sources.** A [Camera3D creator's Go experiment](https://ixora.io/projects/camera-3D/looking-glass-quilt.html)
documents the layout, dimensions and naming. [Looking Glass](https://lookingglassfactory.com/tutorial/what-is-a-quilt)
describes the view order and file convention. The delivery of two moments
in scrambled order and the missing view are our own checks.
