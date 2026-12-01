# Kinetic headline

A launch title for Sorrel 2.0, an assistant that does not exist. Five short shots carry one idea each: a numeral with a colour dot that becomes its decimal, a stacked promise that opens to let a line type in, a call to action whose version number takes four colour passes, a wordmark whose letters replace stickers, and the mark. The film runs 8.4 seconds at 1920 × 1080 and 30 fps, with no sound. [Watch the film](preview.mp4)

![Frame 70. The middle line of the promise types in, each letter passing through tomato, marigold and pink before it turns to ink.](poster.jpg)

## What it shows

A headline here is one editable paragraph, and the choreography is written against its named parts.

- A `<span id="…">` names a range of a paragraph. A `<text-animator target="…">` recolours that range, and a keyed `end` says how far along the range it has reached.
- Several animators on one range make a colour pass. Each starts a few frames after the one before, so a letter is tomato, then marigold, then pink, then ink.
- A `<text-anchor>` fixes a layer to the end of a text. The dot and the `.0` follow the numeral when its copy changes.

## Open it

From the N4 checkout:

```sh
just editor examples/kinetic-headline --frame=70
```

## What to try

| Edit | Where | What to look for |
| --- | --- | --- |
| Change the version to `2.10` | [call.xml](call.xml), the `version` span | At **frame 133** the passes cover four characters in place of three, and `now` moves right to make room. The timing stays. |
| Change the numeral to `12` | [version.xml](version.xml), the `Major` text | At **frames 10 and 40** the dot and the `.0` sit after the wider numeral. Nothing else was moved. |
| Slow the colour pass | [promise.xml](promise.xml), `Middle line` | Move each `end` track's second key six frames later. The letters at **frame 70** are fewer and the pass lasts longer. |
| Bring a letter in earlier | [wordmark.xml](wordmark.xml), the `e` animator | Its key at frame 14 is when the letter appears, counted from the start of the `Name` text. The `Sticker · leaf` layer holds its place until then. |
| Recut the shots | [composition.timeline](composition.timeline) | Each row is one shot. Shorten `call` and the two shots after it start sooner once their rows are moved. |

The three lines of the promise are three text layers, because each moves on its own. The words inside a line stay together in one paragraph.

## Where the motion comes from

The beats follow a private study of a commercial launch film: the cycling dot, the gap that opens for a typed line, the colour passes and the stickers that stand in for letters. That study and its source stay outside this repository. The product, its name, the copy, the palette, the drawings and the typeface here are new.

## Asset provenance

Sorrel is fictional. The project is original N4 example work, dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).

| File | Origin |
| --- | --- |
| `assets/Aileron-Black.otf`, `assets/Aileron-Bold.otf` | Aileron 1.102 by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/fonts/aileron/) under CC0 1.0. Each file states "No Rights Reserved". The files are unchanged. |
| Dot, stickers and leaf mark | Drawn as paths and rectangles in the sequence files. |
| `poster.jpg`, `preview.mp4` | Frame 70 and the full film, rendered from this project by N4. |
