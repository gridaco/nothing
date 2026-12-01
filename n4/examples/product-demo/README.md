# Product demo

A feature demo for Sorrel, an assistant that does not exist. A camera window opens on a plant, the photograph becomes an attachment, a question and its answer arrive, a reminder is set, and the reminder lands on a lock screen. The film runs 6.9 seconds at 1920 × 1080 and 30 fps, with no sound. [Watch the film](preview.mp4)

![Frame 112. The photograph, the question, the typed answer and the reminder chip, which has just been set.](poster.jpg)

## What it shows

An interface is built from ordinary layers, so every part of it can be edited and retimed.

- The camera window is a group with a rounded-rectangle `<mask>`. The mask's `x`, `y`, `width`, `height` and `corner-radius` are keyed, and the group's scale and position carry the photograph into the conversation.
- The answer is one paragraph. A `<text-animator>` with a keyed `end` types it on.
- The reminder chip holds a `<text-anchor>` to the answer's last line, so it sits under the answer however long the answer is.
- A `<camera>` pushes in on the conversation while the photograph shrinks.
- The handset is a rounded rectangle, a masked screen and a notification that rises on its own clock.

## Open it

From the N4 checkout:

```sh
just editor examples/product-demo --frame=112
```

## What to try

| Edit | Where | What to look for |
| --- | --- | --- |
| Shorten the answer to `About once a week. Want a reminder?` | [ask.xml](ask.xml), the `Answer` text | At **frame 120** the chip has moved up under the single line. Its timing is the same. |
| Open the camera window more slowly | [ask.xml](ask.xml), the `<mask>` of `Camera` | Move the second key of all five tracks from frame 12 to 20. Compare **frame 8**. |
| Land the notification later | [remind.xml](remind.xml), `Notification` | Its `span` starts at local frame 20 and its rise takes 12 frames. Change the span to `26 80` and compare film **frame 158**. |
| Change the message | [remind.xml](remind.xml), the `Message` text | The text wraps inside its 436 px box. A third line needs a taller `Card`. |
| Hold the first shot longer | [composition.timeline](composition.timeline) | Lengthen `ask` and start `remind` where it ends. |

## Where the motion comes from

The beats follow a private study of a commercial launch film: the camera window that opens and shrinks into an attachment, the typed reply, the suggested reminder and the notification that rises into a lock screen. That study and its source stay outside this repository. The product, the conversation, the pictures, the layout and the typeface here are new.

## Asset provenance

Sorrel is fictional. The project is original N4 example work, dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).

| File | Origin |
| --- | --- |
| `assets/plant.jpg`, `assets/wallpaper.jpg` | Drawn by [generate.py](generate.py) from the numbers in that file. Run `python3 generate.py` in this folder to draw them again. It needs NumPy and Pillow. |
| `assets/Aileron-Regular.otf`, `assets/Aileron-SemiBold.otf`, `assets/Aileron-Bold.otf` | Aileron 1.102 by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/fonts/aileron/) under CC0 1.0. Each file states "No Rights Reserved". The files are unchanged. |
| Bubble, chip, handset, lock and leaf | Drawn as paths and rectangles in the sequence files. |
| `poster.jpg`, `preview.mp4` | Frame 112 and the full film, rendered from this project by N4. |
