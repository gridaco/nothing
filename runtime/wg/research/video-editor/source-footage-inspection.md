# Inspecting motion and editing source footage

**Working-group discussion note · December 2026.** A separate toolkit could let an agent inspect an ordinary movie, measure motion, and audition conventional edits against the original footage. For an editable Nothing film, the same toolkit could consume Nothing’s public API to ask where a particular layer moved. The project boundary and the meaning of a shared track are open for discussion.

## What the film reviews revealed

Two Luna reviewers and one Astra reviewer independently examined the same two reference films, Square and BVNK. First they described the opening five seconds. Then they searched each full film for its most dynamic and most awkward moments, gave time ranges, and defended each choice against a runner-up. All three used ffprobe, FFmpeg contact sheets, and an image viewer. They sampled more densely around candidate passages. Their judgments covered picture only. The observations below concern these particular copies of the films.

| Observation | Consequence for an inspector |
| --- | --- |
| One reviewer described Square’s opening color change as an upward wipe. In consecutive decoded frames 86 and 87, at 2.640 and 2.671 seconds, the black field switches to blue across the picture. | A tile in an overview needs an address on the source clock. Opening its native neighbors can settle a disagreement about what happened between samples. |
| In Square, one reviewer favored the line drawing resolving into a payment terminal at 8.6–10.7 seconds. Another favored the faster kiosk collage around 22–23.6 seconds. A third recognized the collage but placed its payoff at 24.75 seconds, already on the end card. | Replay competing intervals with a little lead-in and follow-through. “Most interesting” depends on what the viewer follows. A correct description can still point an editor to the wrong frame. |
| In BVNK, two reviewers independently picked the scattered syllables around 53–54 seconds as awkward. The preceding phrase, “No patchwork of providers,” also assembles in pieces. There the fragmentation illustrates the word *patchwork*. | Comparing neighboring uses of the same technique gives an editor evidence for a judgment about readability. A peak pixel-difference score answers a different question. |

A manual measurement on BVNK illustrates what a trail can add. Sampling the orange dollar tile every tenth of a second from 2.6 to 3.4 seconds, its horizontal displacement fell from about 148 pixels in the first interval to 5 in the last, on a 640-pixel-wide decode. The dots show the deceleration. Recovering a particular authored easing curve would require more evidence. These three reviews illustrate inspection needs and provide little basis for ranking models.

## What existing tools cover

| Question | Conventional workflow |
| --- | --- |
| What frames are available, and what did the reviewer see? | ffprobe reports streams and presentation timestamps. FFmpeg extracts frames, crops details at source resolution, burns in time labels, tiles samples and produces replay clips with audio. vcsi packages the timestamped contact sheet as a single command. [ffprobe](https://ffmpeg.org/ffprobe.html) · [FFmpeg filters](https://ffmpeg.org/ffmpeg-filters.html) · [vcsi](https://github.com/amietn/vcsi) |
| Where did the picture change? | ImageMagick compares two aligned frames and returns a difference image and a metric. PySceneDetect proposes shot boundaries and exports scene lists and stills. mpv can loop between two points to review timing at playback speed. [ImageMagick compare](https://imagemagick.org/compare/) · [PySceneDetect](https://www.scenedetect.com/) · [mpv](https://mpv.io/manual/stable/) |
| Where did a feature or subject move? | OpenCV’s pyramidal Lucas–Kanade tracker follows local features. A forward/backward check helps expose drift. MLT’s OpenCV tracker takes a seed rectangle and can persist an animated rectangle for a second pass. [OpenCV optical flow](https://docs.opencv.org/4.x/d4/dee/tutorial_optical_flow.html) · [MLT tracker](https://www.mltframework.org/plugins/FilterOpencv-tracker/) |
| How does an editor use or repair the result? | After Effects applies point tracks to position, rotation, scale and corner pins. Mocha AE follows a textured plane through perspective changes. Blender lets an editor reposition a marker after a feature reappears and refine the intervening track. [After Effects tracking](https://helpx.adobe.com/ca/after-effects/desktop/animate-in-after-effects/track-motion/tracking-stabilizing-motion-cs5.html) · [Mocha AE](https://borisfx.com/products/mocha-ae-cc-mocha-for-after-effects/) · [Blender track refinement](https://docs.blender.org/manual/en/latest/movie_clip/tracking/clip/editing/track.html) |

Agent-facing editors already connect some of these operations. Cuttingfloor documents region tracking, trim, roll and slip edits, previews, and timeline export. Editorvideo-ai documents a box-seeded template tracker that can drive a mask. These are documented capabilities. The film study did not evaluate either editor’s tracking accuracy or export fidelity. [Cuttingfloor](https://github.com/mvp2o-ai/cuttingfloor) · [Editorvideo-ai](https://github.com/metiutek/editorvideo-ai)

## A separate toolkit with track providers

The case for an independent project is that its everyday input could be someone else’s MP4. Atlas layout, crop magnification, image differences, trails, and cut auditions can all evolve independently of the Nothing engine or film format. In this framing, **the toolkit calls Nothing** when a source has authored structure. An agent inspecting ordinary footage can work directly with a decoder and a vision library.

Consider overlaying the path of the dollar tile in a reference movie and an editable recreation:

| Track provider | What the caller selects | What a sample means |
| --- | --- | --- |
| Computer vision | A point or region on a particular decoded frame | An estimate of where the visible feature went. A cut, occlusion, or poor match can end the track. A reviewer can supply a fresh seed. |
| Nothing animation | A particular placement of a layer and a point in its local coordinates | Where the engine evaluates that point in the composition at the requested time. The placement matters when artwork is reused. The point can still have a position while another layer hides it. |

The same trail overlay or position plot could consume either result. To compare them, the reader needs the source and target identity, the sampling times and their clocks, the picture coordinate system and dimensions, and how each sample was obtained. A gap in an estimated track, a hand correction, and an authored point behind an occluder carry different information. A feature measured at half resolution also needs mapping back into the source picture before the paths can be compared.

Nothing already renders ordered frame samples with receipts. Its render API distinguishes a source’s own clock from an enclosing composition’s clock. Its editor supports occurrence-specific layer geometry and hit testing. These are concrete starting points for a Nothing provider. A batch trajectory query remains a possibility. PNGs and timestamped rows would let agents pipe results into familiar image and plotting tools. [Nothing render requests](../../../spec/render-requests.md) · [Editor session](../../../spec/editor-session.md) · [CLI](../../../cli/README.md)

## Two editorial uses

**Follow a character.** Seed a box on a clear frame of the original shot. Inspect a trail or overlay, correct the frame where it slips, and retrack that interval. Use the accepted positions to drive a crop. Keep the measured path available alongside the smoothed crop so the editor can tell whether a jump came from a tracking error or a framing choice.

**Find a match cut.** To cut from a hand lifting a cup to another lifting a microphone, inspect each gesture on its own source clock. Position, direction, speed and phase can suggest pairs of outgoing and incoming frames. Audition several joins with handles and sound, then slip the incoming shot a frame to see whether the lift flows or repeats. A graphic match such as the outline and terminal in Square calls for comparing silhouette, scale and angle. The reusable result is a pair of source ranges an editor can reopen. [Research on character-framing and motion match cuts](https://openaccess.thecvf.com/content/WACV2023/papers/Chen_Match_Cutting_Finding_Cuts_With_Smooth_Visual_Transitions_WACV_2023_paper.pdf)

Open questions include which track shapes can usefully share operations, how a correction refers back to its provider, and whether agents benefit most from a library, a CLI, or recipes composing existing programs. The practical question is whether an editor can take a reported moment back to the right source frames, inspect the evidence, and adjust the edit.
