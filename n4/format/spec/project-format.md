# Authoring a film

A film opens from its folder or its `composition.timeline` index. The index places files and other compositions on tracks over frame intervals. Each visual detail defines the artwork on its own clock. [Working film](../../examples/signal-atlas) · [Design record](../../wg/rfcs/0011-compositions.md)

```text
ident/
  composition.timeline
  intro.xml
  strap.xml
  reprise/
    composition.timeline
    close.xml
```

`ident/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,48) V1 intro
[8,32) V2 strap
[48,96) V1 reprise
```

`ident/reprise/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,24) V1 ../intro
[24,48) V1 close
```

`reprise` is a nested composition. Film frame 55 reads local frame 7 of the second use of `intro`. Editing `intro.xml` affects both uses. Editing a row changes that placement. Outside a quoted path, `#` starts a comment.

## What a row places

A row names its target by a path relative to its own index. A plain name is a file or folder beside the index. A shared target is written with its path, such as `../intro` or `../shared/logo`. There are no search paths.

| Target | Written as | Kind |
| --- | --- | --- |
| A folder holding `composition.timeline` | The folder's name | A composition |
| `<name>.xml` | The name without its extension | Artwork: the layers of a shot or an overlay |
| A movie or a sound | The file's name with its extension | Media, placed as it is |
| `<name>.json` | The name without its extension | A native detail used by engine fixtures |

For a target without an extension, each path segment is either `..` or a name made of ASCII letters, digits, underscores and hyphens. Reject ambiguous targets, including a folder and a detail of the same name or an XML and a JSON detail of the same name. Report missing targets by path and composition cycles by their folder chain.

## Media in a row

A name whose last segment has an extension is a media file, named as it is on disk:

```text
[0,128) A1 assets/pings.wav
[128,192) A1 assets/pings.wav in 128
[192,240) V1 "footage/harbour take 2.mov" in 36
```

- **A movie on V1** fills the frame. It must have the shape of the film. An animated GIF or WebP is a movie.
- **A sound on a sound track** plays from the file. A movie can be named there for its sound.
- **Where it starts** is the row's [in-point](#in-point), in frames. A file states no time of its own.
- **Quotes.** Put the path in double quotes when it holds a space or a `#`. A path cannot hold a double quote.
- **Artwork references.** Omit the extension for XML and JSON details and use the folder name for a composition. The reader rejects `.xml`, `.json`, `.timeline` and the retired `.n4` as media extensions.
- **Images and overlays.** Use an artwork detail with a `<video>` layer for a movie above V1. Place still images through an `<image>` layer on any picture track.

The editor writes these rows when media is dropped on the timeline. [Bringing media in](../../spec/editor-session.md#bringing-media-in)

## Rows

| Row | Meaning |
| --- | --- |
| `V1` | The base picture. A row places artwork, a movie or a composition. Where no V1 row plays, the picture is black. |
| `V2`, `V3`, … | Graphics above the base picture. A higher track paints over a lower one. An overlay can cross a base-picture cut. |
| `A1`, `A2`, … | Sound. A row names the sound file. The tracks are mixed together. The engine maps project-frame boundaries onto the stereo mix sample clock. |
| `CAM` | A cut to a named camera of the V1 row above it, indented by two spaces. Camera cuts use that placement's frames and cover it. |

Intervals are half-open integer project frames. At 24/1 fps, `[0,48)` lasts two seconds. The header takes a positive rational rate up to 240 fps, such as `24000/1001`, and integer canvas dimensions from 1 to 8192 pixels per axis. Order unindented rows by start frame.

Rows on a track must be disjoint. Any track may have gaps. The last row on any track determines the composition length, so sound or artwork can continue over black after the last shot. Number picture tracks from `V1` and sound tracks from `A1` without leading zeros.

An overlay or a sound track can be switched off. Write `track V3 off` or `track A1 off` on a line of its own after the header, one line for each track. The rows of that track stay in the edit. Its overlays are not painted and its sounds are left out of the mix, in the preview and in the export. A composition placed inside keeps its own switches. `V1` has no switch.

```text
composition fps 24/1 size 960x540
track V2 off
track A2 off
[0,48) V1 intro
```

Camera cuts are the only indented rows. To put an edit inside an edit, place a composition.

## In-point

A row may end with `in <frames>`. The placement then shows its target from that frame of the target's own clock, where a row without it starts at frame 0. `[117,326) V1 talk in 12` shows the same pictures at the same film frames as `[105,326) V1 talk` without its first 12. The count is in project frames. Artwork animation, a movie and a sound all read from it. Camera cut rows stay in the placement's frames. One target can so be placed from different points without a second file.

## A composition placed in another

A composition has a clock that starts at zero and a length, which is the end of its last row on any track. A row shows a window of it: `[64,100) V1 reprise in 12` shows frames 12 to 47 of `reprise`. The window must lie inside the composition. Shots, overlays, sound and camera cuts inside are cut to the window.

- **Reuse.** A composition can be placed more than once. Each use shows the same edit, and a change to its index reaches every use.
- **Rate and size.** Every index declares both, so any composition opens as a film on its own. A placed composition must match the film that places it.
- **Track.** A composition is placed on V1.
- **Name.** A composition is named by its folder. The header carries no name.

## Timeline markers

Write a ruler marker at the top level after the header and any track switches. Indent by two spaces under the placement to mark this use of its source.

```text
composition fps 24/1 size 960x540
marker intro at 0f "Opening beat"
marker sound-check range [24f,72f) "Check the dialogue"
[0,96) V1 opening in 8
  marker logo at 32f "Logo lands"
```

An ID is a short name of ASCII letters, digits, underscores and hyphens, unique within the file. A point uses `at`. A range uses `range [start,end)` and has positive length. Addresses are nonnegative. A time ending in `f` counts frames at the rate declared by this timeline; seconds accept integers, decimals and fractions, for example `1s`, `0.5s` and `1/48000s`. The exact seconds numerator and positive denominator each fit within JavaScript's safe integer range. Labels are optional double-quoted strings with JSON escaping.

A placement marker uses source time. In the example, `logo` appears at timeline frame 24. Trimming can hide an annotation while keeping its authored time. A nested timeline defines its own ruler markers in its own file. Every use projects those markers into its parent using the placement start and source in-point, within the half-open source window. Editing the child definition updates all those uses. Marker ranges can overlap, share a start, and cover empty space. Markers do not set the composition's duration or contribute picture or audio.

## Paths inside a detail

Media, image and font paths in a detail are relative to the folder that detail is in. A composition that keeps its assets inside its folder can be copied or moved as one unit.

For example, `intro.xml` can grow a line across a card:

```xml
<sequence background="#14252a">
  <rect name="Rule" x="72" y="268" height="4" fill="#ffba64">
    <animate attributeName="width">
      <key frame="0" value="2"/>
      <key frame="23" value="816"/>
    </animate>
  </rect>
</sequence>
```

A visual leaf owns paint order, transforms, masks, filters and local keyframes. A sequence may have many visual layers inside one timeline placement. Text wraps to its authored width using the supplied font. An imported SVG contributes one drawable. [XML vocabulary](sequence-xml.md) · [Index reader](../../engine/src/project/composition.rs) · [Row grammar and edits](../../engine/src/project/rows.rs)

## Tools

Run `just host-native`, then `target/debug/n4 inspect examples/signal-atlas` to see how Rust resolved this film's occurrences and keys. A placed composition is listed as a definition with its uses, its length and its rows. Open the same folder with the [Python SDK](../../python/README.md) to edit a named layer and validate it against its placements before writing. A detail is named there by its path from the opened folder, such as `intro` or `reprise/close`.

Legacy JSON media details still open. `python3 format/migrations/convert-media-rows.py FOLDER` rewrites eligible rows in place and removes details that are no longer used. The converter retains details with additional authored data, such as non-unity gain or an audio in-point that falls between frame boundaries. [Converter](../migrations/convert-media-rows.py)

A film made before this layout has a `sequences/` folder and indented rows. Convert it once with `python3 format/migrations/convert-to-compositions.py OLD_FOLDER NEW_FOLDER`. The script only reads the old folder and writes a new one. The engine does not open the older layout and names the script when it meets one. [Converter](../migrations/convert-to-compositions.py)

A later development film may already have composition folders named by `composition.n4` indexes. Close the film and run `python3 format/migrations/rename-timelines.py FILM_FOLDER`. The script renames the root and nested indexes in place. Index contents, artwork and asset paths stay intact. It refuses a folder that already has both index names. Run the command on any separately stored timeline that the film references outside its folder. [Renamer](../migrations/rename-timelines.py)
