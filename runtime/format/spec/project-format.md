# Authoring a film

An Nothing film opens from its folder or its `composition.timeline` index. The
index places scenes, media and nested compositions. Each NCF scene defines
artwork on its own clock. [Timeline format specification](../../../timeline/spec/README.md) · [Working film](../../examples/route-card)

## Project layout

`nothing init` creates `composition.timeline` at the project root, a camera close-up, nine motion studies, a word and
a bouncing period in `scenes/`, and a short WAV tap in `assets/`. The base
scene supplies the word and the cover. The tap starts muted. The generated
`README.md`, `AGENTS.md`, `llms.txt`, `alpha.txt`, and bundled film skill explain
how to edit, render, and review it.
[Starter film](../../templates/blank/README.md)

Use `scenes/` for authored artwork and `assets/` for referenced media. These
directory names are optional. Each reference resolves relative to the file
that declares it. Add `scripts/` for project automation. Add `shaders/` if your
authoring workflow uses external shader sources. Keep any pinned `ncf-fonts.json`
beside the entry point you open.

## Exports and reuse

The starter film includes an empty `exports/` folder beside `composition.timeline`.
Use it if you want to keep finished videos with the film. The caller supplies
the output path, and each host can suggest a location in its save dialog. After
a successful export, a host can offer to add the saved file to Media using the
ordinary import workflow. Adding media makes it available to place later.
[Bringing media in](../../spec/editor-session.md#bringing-media-in)

If you keep local exports in `exports/`, you can uncomment `/exports/` in either
or both starter ignore files. If your film already has its own ignore files, you
can add the rule there.

- `.ignore` excludes those files from searches by tools that read it, such as
  ripgrep. [`.ignore` example](../../templates/blank/.ignore) · [ripgrep filtering guide](https://github.com/BurntSushi/ripgrep/blob/master/GUIDE.md#automatic-filtering)
- `.gitignore` tells Git to ignore untracked exports. [`.gitignore` example](../../templates/blank/.gitignore)

The editor scans the project folder for media, so supported exports there can
still appear in Media. To keep using an export after clearing the output folder,
place a copy from `assets/` and keep it with the film.

## Project display name

The opened `composition.timeline` supplies the video project's display name
through the optional `name` field on its composition line.

```text
composition fps 24/1 size 1920x1080 name "Opening Titles"
```

An unnamed root displays its folder name. A standalone NCF scene displays
its filename. Placement references and addresses keep their existing paths
when a display name changes. Choose **File → Rename Project…** to edit the
opened timeline's name, or use the CLI to rename any timeline by path.

```sh
nothing timeline rename ./ident/reprise/composition.timeline "Opening Titles"
```

A folder path selects its `composition.timeline`.
[Composition settings](../../../timeline/spec/README.md#composition-settings)

## Optional project cover

A host can look for `thumbnail.nothing` beside the project entry point.
For a film folder this is beside `composition.timeline`. For a standalone
scene it is beside the opened `.nothing` file. This is a Nothing project
convention that hosts may choose to support.
The Nothing initializer includes an editable starter cover.

The cover is a standalone NCF scene with its own viewport and clock. It can
be a still, contain animation, or reference other scenes with `<sequence>`.
Its relative references are resolved from the cover file, and it uses the
same folder's font bindings. The host chooses what time and size to render,
whether to animate, and when to refresh. The cover contributes to the film
only when the authored film references it as ordinary artwork.
Pass the cover path directly to `nothing check` or `nothing render` to check it
outside the welcome window.
[Route Card cover](../../examples/route-card/thumbnail.nothing) · [Electron behavior](../../hosts/electron/README.md#recent-project-covers)

## Timeline authoring

New Nothing timelines start with `#timeline 0.9`. Existing unversioned files
remain readable and keep their original header during ordinary edits.

### Timeline format version

See [Timeline format version](../../../timeline/spec/README.md#timeline-format-version).

### What a row places

See [What a row places](../../../timeline/spec/README.md#what-a-row-places).

### Media in a row

Use an image paint inside an NCF scene for still images. Place picture-only
footage in an NCF sequence for a movie above V1. An explicitly muted NCF
sequence can carry a movie's picture while a sound row places its soundtrack.
Nothing treats animated GIF and WebP as movies and maps timeline sound boundaries
onto the stereo mix sample clock. The editor writes media rows when media is
dropped on the timeline. [Media row syntax](../../../timeline/spec/README.md#media-in-a-row) · [Bringing media in](../../spec/editor-session.md#bringing-media-in)

For 8-bit H.264 `yuv420p` footage with a coded long edge of at least 1280 pixels
and short edge of at least 720 pixels, Nothing assumes limited-range Rec.709 when
the stream and every frame have no color tags. Nothing reports the assumption for
the source and uses the same interpretation for preview, thumbnails, and
export. Tagged profiles follow their declared interpretation when supported.
An editor opening picture can use the Rec.709 assumption provisionally after
checking its sample. Acceptance still requires the stream and every frame to
qualify. A later conflicting tag fails the open with the source diagnostic.

### Rows

See [Rows and track switches](../../../timeline/spec/README.md#rows).

### In-point

See [In-point](../../../timeline/spec/README.md#in-point).

### A composition placed in another

See [A composition placed in another](../../../timeline/spec/README.md#a-composition-placed-in-another).

### Timeline markers

See [Timeline markers](../../../timeline/spec/README.md#timeline-markers).

## NCF scenes

Place an NCF scene by its path on a picture track. The timeline controls the
interval and in-point of each use. [Scene placement and timing](../../../timeline/spec/README.md#ncf-scenes)

An NCF master can also open directly. Its `width` and `height` establish the
native viewport. The farthest root-clock sequence end defines the output range.
Without a cut, the last key determines the preview extent, and an untimed still
has one output frame. `nothing render` and `nothing export` accept `--fps` for a standalone
master. Changing that rate only changes the sample instants. The standalone
master's `<sequence>` elements own its cuts. [Canonical sequence timing](../../../ncf/spec/sequences.md)

For a [still image](../../../ncf/spec/still-images.md), use a relative
`href` ending in `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif` or `.svg`.
The suffix must match the contents. Use a single-image GIF or a static
WebP. An `image` paint centers and crops the artwork to cover its shape.
A [mesh](../../../ncf/spec/painted-meshes.md#texture-files) bends the same
artwork using a fixed grid. Supply a `viewBox` or explicit dimensions for
an SVG texture. [Examples and compatibility](../../spec/image-formats.md)

The native renderer samples [Level 1 character rigs](../../../ncf/spec/README.md)
in standalone and placed scenes. A rig element, an unqualified
group `id` or an animation of `order` enables rig semantics across a document,
including inline sequences. With none of these, a bare `order` retains its
old meaning as opaque metadata. Namespace host fields before adding motion
to a scene. A referenced `.nothing` file is a separate document.
[Native checks and limits](../../docs/tests.md#character-and-rig-motion)

A timed sequence can reference another NCF scene or picture-only footage,
including animated GIF and WebP. Picture samples use the source's presentation
times. The native audio profile accepts audio-only stereo 48 kHz PCM WAV with
a source phase aligned to the project sample grid. For playback and export,
each sample uses the gain keys of every enclosing sequence on that
placement's parent clock. A gain morph target on an active audio path
is unsupported. Place movies with
soundtracks directly on timeline picture and sound rows while NCF soundtrack
sampling is pending. [Canonical audio and video timing](../../../ncf/spec/sequences.md)

Media and image references inside a scene are relative to that scene file. Named
2D views and their cuts belong to the scene. A wrapper scene can frame a
shared artwork source differently for one editorial use.
[NCF camera contract](../../../ncf/spec/spatial.md#cameras)

### Font resolution

NCF text requests a family and weight. With no font manifest, Nothing uses the host’s
installed fonts. For reproducible output, place `ncf-fonts.json` beside the
opened `composition.timeline` or standalone master. Its array is the complete
font collection for that project, including referenced scenes. Ship each file
under the project directory. Each entry gives a family, weight, relative path
and optional zero-based `face-index` (default `0`).

Nothing selects the nearest available weight within the requested family. If the
family is missing in a pinned project, the first face supplies the substitute
and Nothing reports the authored request. For missing glyphs Nothing tries the supplied
faces in manifest order. Include both the primary and the fallback faces when
moving the project. Font resolution preserves the family and weight in the
authored scene. [NCF fonts](../../../ncf/spec/fonts.md)

```json
[{"family":"Caption Sans","weight":400,"path":"assets/caption.ttf","face-index":0}]
```

### Inspect missing font families

Run `nothing fonts <project>` with a project directory, `composition.timeline`, or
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
`font_report()`. The `nothing check` JSON receipt includes `missingFamilies`.
Render results report substitutions and missing glyphs used by the sampled
picture. `nothing render`, `nothing thumbnail`, and `nothing export` deliver a picture with
those diagnostics by default. Pass `--strict` to fail an affected sample.
A broken pinned face or a text request with no usable face produces an
error. [Render policy](../../spec/render-requests.md#render-policy-and-diagnostics)

## Tools

Run `just host-native`, then `target/debug/nothing inspect examples/route-card`
to see the occurrences and shared definitions. Use `inspect --placement` to
inspect a particular use. The [Python SDK](../../../sdk/python/README.md) edits
authored scene elements and validates every use of the candidate before
publication. Scene identifiers are project-relative paths such as
`intro.nothing` or `reprise/close.nothing`. [Manual migration](../migrations/ncf.md)
