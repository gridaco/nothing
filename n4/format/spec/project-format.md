# Authoring a film

A film opens from its folder or its `composition.timeline` index. The index places files and other compositions on tracks over frame intervals. Each NCF scene defines the artwork on its own clock. [Working film](../../examples/route-card) · [Design record](../../wg/rfcs/0011-compositions.md)

```text
ident/
  composition.timeline
  intro.nothing
  strap.nothing
  reprise/
    composition.timeline
    close.nothing
```

`ident/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,48) V1 intro.nothing
[8,32) V2 strap.nothing
[48,96) V1 reprise
```

`ident/reprise/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,24) V1 ../intro.nothing
[24,48) V1 close.nothing
```

`reprise` is a nested composition. Film frame 55 reads local frame 7 of the second use of `intro`. Editing `intro.nothing` affects both uses. Editing a row changes that placement. Outside a quoted path, `#` starts a comment.

## Optional project cover

A host can look for `thumbnail.nothing` beside the project entry point.
For a film folder this is beside `composition.timeline`. For a standalone
scene it is beside the opened `.nothing` file. This is an N4 project
convention that hosts may choose to support.
The N4 initializer includes an editable starter cover.

The cover is a standalone NCF scene with its own viewport and clock. It can
be a still, contain animation, or reference other scenes with `<sequence>`.
Its relative references are resolved from the cover file, and it uses the
same folder's font bindings. The host chooses what time and size to render,
whether to animate, and when to refresh. The cover contributes to the film
only when the authored film references it as ordinary artwork.
Pass the cover path directly to `n4 validate` or `n4 render` to check it
outside the welcome window.
[Route Card cover](../../examples/route-card/thumbnail.nothing) · [Electron behavior](../../hosts/electron/README.md#recent-project-covers)

## What a row places

A row names its target by a path relative to its own index. An extensionless target names a composition folder. A shared scene is written with its path, such as `../intro.nothing` or `../shared/logo.nothing`. There are no search paths.

| Target | Written as | Kind |
| --- | --- | --- |
| A folder holding `composition.timeline` | The folder's name | A composition |
| `<name>.nothing` | The file's name including `.nothing` | An editable NCF scene on a picture track |
| A movie or a sound | The file's name with its extension | Media, placed as it is |

For a target without an extension, each path segment is either `..` or a name made of ASCII letters, digits, underscores and hyphens. Report missing targets by path and composition cycles by their folder chain.

## Media in a row

A media row names its file as it is on disk:

```text
[0,128) A1 assets/pings.wav
[128,192) A1 assets/pings.wav in 128
[192,240) V1 "footage/harbour take 2.mov" in 36
```

- **A movie on V1** fills the frame. It must have the shape of the film. An animated GIF or WebP is a movie.
- **A sound on a sound track** plays from the file. A movie can be named there for its sound.
- **Where it starts** is the row's [in-point](#in-point), in frames. A file states no time of its own.
- **Quotes.** Put the path in double quotes when it holds a space or a `#`. A path cannot hold a double quote.
- **Images and overlays.** Use an image paint inside an NCF scene for still images. Place picture-only footage in an NCF sequence for a movie above V1. An explicitly muted NCF sequence can carry a movie's picture while a sound row places its soundtrack.

The editor writes these rows when media is dropped on the timeline. [Bringing media in](../../spec/editor-session.md#bringing-media-in)

## Rows

| Row | Meaning |
| --- | --- |
| `V1` | The base picture. A row places artwork, a movie or a composition. Where no V1 row plays, the picture is black. |
| `V2`, `V3`, … | Graphics above the base picture. A higher track paints over a lower one. An overlay can cross a base-picture cut. |
| `A1`, `A2`, … | Sound. A row names the sound file. The tracks are mixed together. The engine maps project-frame boundaries onto the stereo mix sample clock. |

Intervals are half-open integer project frames. At 24/1 fps, `[0,48)` lasts two seconds. The header takes a positive rational rate up to 240 fps, such as `24000/1001`, and integer canvas dimensions from 1 to 8192 pixels per axis. Order placement rows by start frame.

Rows on a track must be disjoint. Any track may have gaps. The last row on any track determines the composition length, so sound or artwork can continue over black after the last shot. Number picture tracks from `V1` and sound tracks from `A1` without leading zeros.

An overlay or a sound track can be switched off. Write `track V3 off` or `track A1 off` on a line of its own after the header, one line for each track. The rows of that track stay in the edit. Its overlays are not painted and its sounds are left out of the mix, in the preview and in the export. A composition placed inside keeps its own switches. `V1` has no switch.

```text
composition fps 24/1 size 960x540
track V2 off
track A2 off
[0,48) V1 intro.nothing
```

To put an edit inside an edit, place a composition.

## In-point

A row may end with `in <frames>`. Convert the count from the containing index's frame rate to elapsed seconds, then sample the source at that offset. Without an in-point the source starts at zero. At 24 fps, `in 12` starts half a second into the scene, even when the scene authors its keys at 30 fps. `[117,326) V1 talk.nothing in 12` samples the same source times as `[105,326) V1 talk.nothing` with its first 12 frames trimmed. Artwork, movies and sound use that same offset. Reuse the source at another offset with a separate row.

## A composition placed in another

A composition has a clock that starts at zero and a length, which is the end of its last row on any track. A row shows a window of it: `[64,100) V1 reprise in 12` shows frames 12 to 47 of `reprise`. The window must lie inside the composition. Shots, overlays and sound inside are cut to the window.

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
[0,96) V1 opening.nothing in 8
  marker logo at 32f "Logo lands"
```

An ID is a short name of ASCII letters, digits, underscores and hyphens, unique within the file. A point uses `at`. A range uses `range [start,end)` and has positive length. Addresses are nonnegative. A time ending in `f` counts frames at the rate declared by this timeline; seconds accept integers, decimals and fractions, for example `1s`, `0.5s` and `1/48000s`. The exact seconds numerator and positive denominator each fit within JavaScript's safe integer range. Labels are optional double-quoted strings with JSON escaping.

A placement marker uses source time. In the example, `logo` appears at timeline frame 24. Trimming can hide an annotation while keeping its authored time. A nested timeline defines its own ruler markers in its own file. Every use projects those markers into its parent using the placement start and source in-point, within the half-open source window. Editing the child definition updates all those uses. Marker ranges can overlap, share a start, and cover empty space. Markers do not set the composition's duration or contribute picture or audio.

## NCF scenes

Place an editable NCF scene by its explicit path on V1 or an overlay track.
The timeline row owns that use's interval and in-point. Both are measured on
the timeline's clock. At project frame `f`, the scene receives exact seconds
equal to `(f - row-start + in-point) / timeline-fps`. Its authored `frame-rate`
resolves its own frame-based keys and sequences. Reusing the same file shares
artwork. Trimming a row keeps the other uses' timing.

```text
composition fps 30/1 size 960x540
[0,60) V1 titles.nothing
[60,120) V1 titles.nothing in 15
```

An NCF master can also open directly. Its `width` and `height` establish the
native viewport. The farthest root-clock sequence end defines the output range.
Without a cut, the last key determines the preview extent, and an untimed still
has one output frame. `n4 render` and `n4 export` accept `--fps` for a standalone
master. Changing that rate only changes the sample instants. The standalone
master's `<sequence>` elements own its cuts. [Canonical sequence timing](../../../ncf/spec/sequences.md)

A timed sequence can reference another NCF scene or picture-only footage,
including animated GIF and WebP. Picture samples use the source's presentation
times. The native audio profile accepts audio-only stereo 48 kHz PCM WAV with
static sequence gain and a source phase aligned to the project sample grid.
The same mapped cut contributes to playback and export. Place movies with
soundtracks directly on timeline picture and sound rows while NCF soundtrack
sampling is pending. [Canonical audio and video timing](../../../ncf/spec/sequences.md)

Media and image references inside a scene are relative to that scene file. Named
2D views and their cuts belong to the scene. A wrapper scene can frame a
shared artwork source differently for one editorial use.
[NCF camera contract](../../../ncf/spec/spatial.md#cameras)

### Font resolution

NCF text requests a family and weight. With no font manifest, N4 uses the host’s
installed fonts. For reproducible output, place `ncf-fonts.json` beside the
opened `composition.timeline` or standalone master. Its array is the complete
font collection for that project, including referenced scenes. Ship each file
under the project directory. Each entry gives a family, weight, relative path
and optional zero-based `face-index` (default `0`).

N4 selects the nearest available weight within the requested family. If the
family is missing in a pinned project, the first face supplies the substitute
and N4 reports the authored request. For missing glyphs N4 tries the supplied
faces in manifest order. Include both the primary and the fallback faces when
moving the project. Font resolution preserves the family and weight in the
authored scene. [NCF fonts](../../../ncf/spec/fonts.md)

```json
[{"family":"Caption Sans","weight":400,"path":"assets/caption.ttf","face-index":0}]
```

### Inspect missing font families

Run `n4 fonts <project>` with a project directory, `composition.timeline`, or
a standalone `.nothing` file. It reads the authored sources and their font
bindings. It works with offline footage and images and requires no GPU.
When all requested families resolve, stdout contains `{"missingFamilies":[]}`.
A missing family is recoverable if the resolver can supply a substitute.

Each missing family has a `uses` list with the project-relative file, one-based
line and column, and XML element. A base text or span request includes its
effective weight and substitute family. An explicit family animation key has
`null` for both fields because its sampled weight can vary. The list includes
disabled placements and keys outside visible cuts. Placing one scene repeatedly
reports each authored site once. Nearest-weight matches and successful glyph
fallback are ordinary font resolution.

The Rust API exposes the same inventory through `FontReport::load(path)`.
An open `AuthoringDocument` already holds the result for its revision through
`font_report()`. The `n4 validate` JSON receipt includes `missingFamilies`.
`n4 render`, `n4 thumbnail`, and `n4 export` print one warning per missing
family and continue with the resolved substitute. A broken pinned face or a
text request with no usable face produces an error. Missing-glyph diagnostics
identify uncovered text during shaping.

## Tools

Run `just host-native`, then `target/debug/n4 inspect examples/route-card`
to see the occurrences and shared definitions. Use `inspect --placement` to
inspect a particular use. The [Python SDK](../../python/README.md) edits
authored scene elements and validates every use of the candidate before
publication. Scene identifiers are project-relative paths such as
`intro.nothing` or `reprise/close.nothing`. [Manual migration](../migrations/ncf.md)
