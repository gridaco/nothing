# Authoring a film

A film is a folder with an index file named `composition.n4`. Open the folder, or pass the index directly. The index describes the edit: what plays, on which track, over which frames. Each row places a file or another folder. A visual detail describes the layers that produce a picture at a local time. [Working film](../spikes/examples/signal-atlas) · [Design record](../spikes/rfcs/0011-compositions.md)

```text
ident/
  composition.n4
  intro.xml
  strap.xml
  reprise/
    composition.n4
    close.xml
```

`ident/composition.n4`:

```text
composition fps 24/1 size 960x540
[0,48) V1 intro
[8,32) V2 strap
[48,96) V1 reprise
```

`ident/reprise/composition.n4`:

```text
composition fps 24/1 size 960x540
[0,24) V1 ../intro
[24,48) V1 close
```

`reprise` is a **composition**: a folder with an index of its own, placed like any other row. A film frame of 55 requests local frame 7 of the second use of `intro`. Editing `intro.xml` affects both uses. Editing a row changes just that use. A `#` starts a comment.

## What a row places

A row names its target by a path relative to its own index. A plain name is a file or folder beside the index. A shared target is written with its path, such as `../intro` or `../shared/logo`. Each segment uses ASCII letters, digits, underscores and hyphens, and the row leaves out the file extension. There are no search paths.

| Target | Kind |
| --- | --- |
| A folder holding `composition.n4` | A composition |
| `<name>.xml` | Artwork: the layers of a shot or an overlay |
| `<name>.json` | Media: a footage shot or a sound, or a native visual detail used by engine fixtures |

One name is one thing. A folder and a file under the same name, or an `.xml` and a `.json`, are an error. So are a missing target and a composition that contains itself. The message gives the path, and for a cycle the chain of folders.

## Rows

| Row | Meaning in this alpha |
| --- | --- |
| `V1` | The base picture. Its intervals cover the composition continuously from frame 0. A row places artwork, footage or a composition. |
| `V2` | A graphics placement above the base picture. It can cross a base-picture cut. A `track V2 off` directive after the header temporarily disables the overlays of that composition. |
| `A1` | An audio placement. Its `.json` detail identifies the source. The engine maps project-frame boundaries onto the stereo mix sample clock. |
| `CAM` | A cut to a named camera of the V1 row above it, indented by two spaces. Camera cuts use that placement's frames and cover it. |

Intervals are half-open integer project frames. The start is visible and the end belongs to the next interval. At 24/1 fps, `[0,48)` lasts two seconds. The header also accepts rational rates such as `24000/1001`. Order rows by start frame. The format accepts one V1, V2 and A1 lane per composition. V2 and A1 may contain gaps. Placements on a single lane must be disjoint and end within the picture.

Camera cuts are the only indented rows. To put an edit inside an edit, place a composition.

## In-point

A row may end with `in <frames>`. The placement then shows its target from that frame of the target's own clock, where a row without it starts at frame 0. `[117,326) V1 talk in 12` shows the same pictures at the same film frames as `[105,326) V1 talk` without its first 12. The count is in project frames. Artwork animation, footage and sound all read from it, and a footage or sound detail's own starting point is added underneath. Camera cut rows stay in the placement's frames. One target can so be placed from different points without a second file.

## A composition placed in another

A composition has a clock that starts at zero and a length, which is the extent of its own V1 rows. A row shows a window of it: `[64,100) V1 reprise in 12` shows frames 12 to 47 of `reprise`. The window must lie inside the composition. Shots, overlays, sound and camera cuts inside are cut to the window.

- **Reuse.** A composition can be placed more than once. Each use shows the same edit, and a change to its index reaches every use.
- **Rate and size.** Every index declares both, so any composition opens as a film on its own. A placed composition must match the film that places it.
- **Track.** A composition is placed on V1.
- **Name.** A composition is named by its folder. The header carries no name.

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

A visual leaf owns paint order, transforms, masks, filters and local keyframes. A sequence may have many visual layers inside one timeline placement. Text wraps to its authored width using the supplied font. An imported SVG contributes one drawable. [XML vocabulary](../spikes/docs/research/video-editor/sequence-xml.md) · [Index reader](../spikes/engine/src/project/composition.rs) · [Row grammar and edits](../spikes/engine/src/project/rows.rs)

## Tools

Run `just host-native`, then `spikes/engine/target/debug/n4 inspect spikes/examples/signal-atlas` to see how Rust resolved this film's occurrences and keys. A placed composition is listed as a definition with its uses, its length and its rows. Open the same folder with the [Python SDK](../spikes/sdk/python/README.md) to edit a named layer and validate it against its placements before writing. A detail is named there by its path from the opened folder, such as `intro` or `reprise/close`.

A film made before this layout has a `sequences/` folder and indented rows. Convert it once with `python3 scripts/convert-to-compositions.py OLD_FOLDER NEW_FOLDER`. The script only reads the old folder and writes a new one. The engine does not open the older layout and names the script when it meets one. [Converter](../scripts/convert-to-compositions.py)
