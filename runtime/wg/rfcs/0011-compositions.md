# RFC 0011 — One kind of composition, placed by reference

The examples and migration record use the current `composition.timeline` spelling. The [archive](../../../archive/cutover.md) preserves the original proposal. The current filename and version migration rules are in the [composition index specification](../../../timeline/spec/README.md).

**Status** — Accepted November 30, 2026 with the recommended defaults below, and implemented. All six steps of the [migration](#migration) are done. The engine, the editor, the tools, the examples and the tests use composition folders, and the reader no longer opens the older layout. [Format](../../../timeline/spec/README.md)

A film is a directory an agent and a person both edit as text. This proposal makes every level of that directory follow one pattern. A **composition** is a folder with an index file. The index places artwork, media and other compositions on a clock of its own. The film is the composition you open. A composition placed inside another is the same kind of thing, read by the same rules.

## What does not work today

Nothing has three things that hold time, each with its own rules.

| Thing | Where it lives | Length of its own | Used twice | Trimmed at its use |
| --- | --- | --- | --- | --- |
| The master | `project.proj` | Yes | No, it is the root | No |
| A nested sequence | Indented rows under a V1 row | No, its rows must fill the parent | No, its name must be unique | No, the reader rejects an in-point |
| A detail | `sequences/<id>.xml` or `.json` | No | Yes | Yes, since the [in-point](../../../timeline/spec/README.md#in-point) |

The middle row is the weak one. In Signal Atlas the `analysis` shot is an edit inside the edit. A creator cannot place it a second time, show its last two seconds, or hand it to an agent as a unit. An editor that reorders shots has to carry its indented block of text. Each of those is ordinary work on a clip in every tool surveyed below.

## What other fields do

The same problem appears in video interchange, scene description, game authoring and build tooling. Four findings recur.

| Finding | Evidence |
| --- | --- |
| A use is a reference plus per-use data. It is never a copy, and it never edits the definition. | Final Cut Pro XML `ref-clip`, After Effects and Lottie precompositions, MLT producers, USD references, Godot scene instances, Unity prefab instances, Terraform `module` blocks |
| The root is the same kind of thing as a nested unit. Where it is not, features are lost on nesting. | Same kind: FCPXML `sequence`, MLT, Kdenlive, Godot scenes, USD layers, Kustomize ("any kustomization can be a base"). Special root: OTIO `Timeline` cannot be nested and OTIO "does not support instancing". Lottie's root alone carries rate and size. Unreal level instances lose their blueprints and world settings. |
| A reference is resolved relative to the file that states it. | USD anchors a path to the layer that authored the arc. Cargo path dependencies and Kustomize resources are relative to the declaring manifest. Compose gives each include its own project directory. |
| Cycles and missing references are errors that name the path. | Kustomize reports the visited root. USD has composition errors for arc and sublayer cycles. Kdenlive and Blender forbid a sequence inside itself. |

They differ in two places that matter here.

- **Who owns rate and size.** The definition in FCPXML and After Effects, with a conform at the use. The whole document in MLT and Kdenlive, where every sequence shares one profile. USD reads stage settings from the root only, with one exception: a referenced layer's time rate is honored and rescaled.
- **How a definition is identified.** A readable path (Unreal) needs redirectors after a rename. An opaque id in a sidecar (Unity) breaks when the sidecar is lost. A path plus an id declared in the file itself (Godot) is readable but carries two truths.

Per-use overrides are the known hazard. Unity addresses some overrides by position, and they drift when the source changes. USD silently ignores an override whose target has moved. Godot, by forum accounts, keeps a nested scene opaque unless the author opts in.

## Proposal

1. **A composition is a folder with one index file of a fixed name.** The folder's name is the composition's name. Any composition opens as a film.
2. **A row places a thing by a path relative to its own index.** A plain name is a file or folder beside the index. A shared thing is written with its relative path, such as `../shared/logo`. There are no search paths and no globs.
3. **A name resolves to exactly one of three kinds.** A folder holding an index is a composition. An `.xml` file is artwork. A `.json` file is media. Two candidates for one name are an error, as two detail files are today.
4. **Everything placeable keeps the same contract.** It has a clock that starts at zero. A row shows it over an interval, from an optional in-point. A composition's length is the end of its last row on any track. A row may show any window inside that length.
5. **Nesting is always by reference.** Indented V1, V2 and A1 rows under a V1 row are removed from the grammar. Two ways to nest would keep the weak one alive.
6. **Data about one use stays on the row.** That is the interval, the in-point and the camera cut rows beneath a shot. A use does not change what it places.
7. **Paths inside a composition are relative to its folder.** This includes fonts, images and footage named by its artwork. A folder that keeps its assets inside it can be copied or moved as one unit.
8. **A composition that contains itself, and a row whose target is missing, are errors.** The message gives the absolute path and, for a cycle, the chain of placements.

### Signal Atlas before and after

Today, in `project.proj`:

```text
project signal-atlas fps 24/1 size 960x540
[0,64) V1 survey
[0,56) V2 transmission
[0,128) A1 score
[64,128) V1 analysis
  [0,64) V1 sounding
[128,192) V1 survey
  [0,12) CAM wide
  [12,48) CAM detail
  [48,64) CAM wide
[128,192) V2 transmission
[128,192) A1 reprise
```

As shipped. The folder is the film:

```text
signal-atlas/
  composition.timeline
  survey.xml
  sounding.xml
  transmission.xml
  analysis/
    composition.timeline
  assets/
```

`signal-atlas/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,64) V1 survey
[0,56) V2 transmission
[0,128) A1 assets/pings.wav
[64,128) V1 analysis
[128,192) V1 survey
  [0,12) CAM wide
  [12,48) CAM detail
  [48,64) CAM wide
[128,192) V2 transmission
[128,192) A1 assets/pings.wav in 128
```

`signal-atlas/analysis/composition.timeline`:

```text
composition fps 24/1 size 960x540
[0,64) V1 ../sounding
```

`analysis` is now placed like any shot. `[64,100) V1 analysis in 28` shows its last 36 frames. A second row can place it again.

The example is what the converter wrote, so one thing could still be tidied by hand. `sounding.xml` could move into `analysis/`, with its asset paths rewritten as `../assets/…`. Its two sound rows have since been tidied: each names `assets/pings.wav`, and the second reads it from frame 128. [Media in a row](../../../timeline/spec/README.md#media-in-a-row)

## Rules for a text an agent edits

The format's first reader is often a language model. What is measured about how models edit text is narrower than common advice suggests, so each rule names its footing.

| Rule | Footing |
| --- | --- |
| One fixed index filename, the same at every level. `find . -name composition.timeline` lists every composition. | Convention: Cargo, Kustomize, Compose |
| Every row is a unique line: an interval, a track and a name. An edit replaces one exact line. | Measured: exact search-and-replace is the most reliable edit style for capable models (Diff-XYZ; Anthropic's SWE-bench report requires a single match) |
| Address things by name, never by line number or position. | Vendor guidance from Anthropic and OpenAI. Unity's positional overrides show the cost. |
| Keep each index small by splitting an edit into compositions. | Vendor guidance on context size |
| Do not wrap authored text in JSON or require escaping. | Measured on code: models scored lower returning edits inside JSON (Aider, 2023 and 2024) |
| Read whitespace tolerantly and write deterministically. | Measured: strict patch matching gave nine times the edit errors in one study. Deterministic writing is an inference from exact-match editing. |
| Put instructions for an agent in an `AGENTS.md` inside the composition it describes. The nearest one applies. | Convention: AGENTS.md, as Signal Atlas already does |
| A validation error names an absolute path and the row. | Vendor guidance on actionable tool errors |

No benchmark was found that compares line-oriented text with YAML, JSON or XML for editing existing files. The row grammar is kept on the strength of the rules above, not on a format comparison.

## Consequences for the engine and editor

- **Reader.** It loads a tree of indexes. The inspection already separates placements from definitions and lists the uses of each. A composition becomes a definition like an artwork file.
- **Clocks.** A nested composition's rows are evaluated on its own clock and shown through the window of each use. The in-point rule for a leaf and for a composition is then the same code.
- **Editor.** Entering a scope opens that composition's index. Slide, trim and reorder already rewrite rows of one file and carry over. Reorder no longer moves blocks of nested text.
- **History.** One edit can touch more than one file, for example making a use independent. The session keeps a set of files per revision. Editing artwork needs this as well.
- **Change reports.** A changed composition damages every use of it over that use's window, as a shared artwork file does today.
- **Examples and tests.** Signal Atlas and the fixtures that nest are converted once by a script. The reader does not keep the old grammar.

## Delivery order and exit tests

| Step | Build | Exit test |
| --- | --- | --- |
| 1 | Read a composition folder. Resolve names beside the index and by relative path. Report a missing target and a cycle. | The converted Signal Atlas renders the same bytes as today at every frame. A cycle of two compositions names both. |
| 2 | Give a composition its own length and let a row show a window of it. | `analysis` placed twice with different in-points matches the untrimmed film at each kept frame. |
| 3 | Resolve asset paths from the composition's own folder. | Copy `analysis` alone to an empty directory and render it as a film. |
| 4 | Open any composition in the editor. Keep edits and history per file. | Reorder inside `analysis` from the parent film, undo, save, and check that only `analysis/composition.timeline` changed. |
| 5 | Convert the examples, fixtures and documents. Remove inline nesting from the reader. | No test or document names `project.proj`. |

## Decisions

The recommended column is the accepted choice. The alternatives stay recorded for a later review.

| Decision | Accepted | Alternative | What the choice costs |
| --- | --- | --- | --- |
| Index filename | `composition.timeline`, fixed | Keep `project.proj`; or `index.timeline` | A new name touches every document and test once. A generic `index` collides with other tools. |
| Composition name | The folder name only. The header drops the name. | A name in the header as well | Two names can disagree, as Godot's path and id can. |
| Where leaf files live | Beside the index | Keep a `sequences/` folder per composition | A fixed subfolder is a hidden search path and lengthens every shared reference. |
| Frame rate and size | Every index declares both. A placed composition must match its parent. | Inherit from the root; or convert at the use as FCPXML does | Declaring makes each composition openable alone. Matching defers rate conversion and fitting until an edit needs them. |
| Stable identity beyond the path | None yet. A move is a rewrite of the rows that name it. | An id line in the index, as Godot does | An id survives a rename made outside the tools and adds a second truth. |
| Per-use overrides of inner properties | Not in this proposal. To vary a use, copy the folder. | A sparse patch on the row | Overrides need names for layers. The editor addresses layers by position today. |
| V1 rows | Keep explicit intervals | State only a length and let order give the start, as OTIO, AAF and IMF do | Explicit starts answer "what plays at frame 105" by search. They also make one retime rewrite every later row, which is arithmetic an agent can get wrong. |

## Migration

The old layout is read in more places than the reader. A survey on the day of acceptance found `project.proj` named 84 times in 45 tracked files, the `sequences/` folder fixed in the reader, the watcher, the SDK and the harness, and inline nesting used by Signal Atlas, eleven test files and two private films.

The migration keeps one strong check throughout: **the old reader stays until the last step, and a converted project must render the same bytes as its original at every frame.**

| Step | Work | Check |
| --- | --- | --- |
| 1 · Converter | A script reads an old project and writes a new folder beside it. It never edits in place. The master becomes `composition.timeline`, leaf files move beside it, and each inline nested sequence becomes a subfolder with its own index. A nested index names the leaves it uses as `../name`, so no path inside an artwork file changes. | Convert Signal Atlas and Field Unit. Read the result by eye. |
| 2 · Reader | Load a tree of indexes next to the old reader, chosen by which file the folder holds. Resolve names beside the index and by relative path. A composition gets its own length and each use shows a window of it, which clips the shots, overlays, sound and camera cuts inside. Rate and size must match the parent. Report a missing target and a cycle with paths. | Every frame of converted Signal Atlas equals the original. `analysis` placed twice with different in-points equals the untrimmed film at each kept frame. Two compositions that place each other name both. |
| 3 · Inspection and change reports | A composition is a definition with uses. A use lists the children its window shows. A changed index damages each use over its window. The watcher observes every index. | Selective invalidation on converted Signal Atlas matches a fresh open. |
| 4 · Editor | A scope is a composition. An edit rewrites the index of the composition being edited, so it reaches every use. A revision holds a set of files, and save, undo and conflict detection work per file. | Slide, trim and reorder inside `analysis` from the parent film. Undo, save, and check that only `analysis/composition.timeline` changed. |
| 5 · Tools | The CLI, the Electron harness and the Python SDK open a composition folder. Detail names become relative paths. | `just host-test` and the SDK tests on converted projects. |
| 6 · Cutover | Convert the examples, fixtures, tests and documents. Remove the old reader, inline nesting and the `.proj` name. | No test or document names `project.proj`. The full suites pass. |

**Done.** All six steps. Converter (`39af076a:format/migrations/convert-to-compositions.py`) · [Reader](../../engine/src/project/composition.rs) · [Row grammar and edits](../../engine/src/project/rows.rs) · Composition tests (`39af076a:engine/tests/compositions.rs`)

- **Same film.** Before the cutover, converted Signal Atlas matched its original at all 192 frames, in its placements and in its sound mix. After the examples were converted in place, sampled frames of Signal Atlas and Field Unit matched renders of the old layout.
- **Reuse.** A composition placed twice shows a window of the same edit, with its overlay and camera cut where the window puts them. Any composition opens as a film, and the row edits work on its index.
- **Errors.** A cycle, a missing target, indented rows, a window past the end, a mismatched rate, and a folder and a file under one name are reported with their paths.
- **Inspection.** A placed composition is a definition, keyed by its path under the opened folder. It lists its uses, its length and its rows.
- **Changes.** The watcher follows every index. A changed index damages each use over its window. After such a change, every frame of Signal Atlas matches a fresh open.
- **Editing.** A row reached through a use is rewritten in the composition's index, so slide, trim, reorder and the V2 switch reach every use. The session holds the text of every index. Undo restores that set, each edit is written to the one index it changed, and a change on disk to any of them is read in. [Editor contract](../../spec/editor-session.md#history-and-writeback)
- **Tools.** The command line, the sidecar, the Electron harness and the Python SDK open a composition folder. A detail is named by its path from the opened folder. The harness drags clips inside a use that shows its whole composition. Sidecar check (`39af076a:web/editor-kit/test/native-compositions.mjs`) · [SDK tests](../../../sdk/python/parity/test_authoring.py)
- **Cutover.** Signal Atlas and Field Unit are composition folders. The fixtures and tests were rewritten, with each indented edit as a folder of its own. The old reader, inline nesting and the `.proj` name are removed from the engine, the harness and the SDK.

**What still names the old layout.** This document, the converter, the one test that feeds the converter a small film in the old layout, and the engine's message that tells the owner of such a film to convert it. The converter stays for films made before the cutover.

**Known limit.** Inside a use that shows only a window of its composition, the harness does not start a drag. The use lists only the rows in the window, so the timeline cannot yet draw the limits or the other shots. The engine edits such a row by command. Final Cut Pro shows the whole compound clip with the part outside the window shaded, which is the likely answer here.

### What a use reports

A window can cut a row of the composition it shows, or hide it. Step 3 settled what the inspection says then, following Final Cut Pro and After Effects: the timeline of a trimmed compound clip shows only what plays, and opening the clip shows all of it.

| Where | What is listed |
| --- | --- |
| A use | The rows its window shows. `local` is the row's interval in its own index, so its address does not depend on the window. `project` is the film frames it has in this use. `in` is the first frame of its definition this use shows. A hidden row is absent. |
| The definition | Every row on the composition's own clock, with its camera cuts, whatever any use shows of it. |

A camera cut row under a shot follows the same rule: its address is the one its index gives it, and its film frames are the part this use shows. A file that no use shows is still read, checked and listed, and so is the window of a use that an outer window hides. A composition that could not open alone cannot be placed.

The change report follows the same split.

- **A row changed inside a composition.** Each use reports it at its own address, over the film frames that use gives it.
- **A use shows another window.** The use is reported over its film range. The rows inside keep their addresses.
- **A window change that hides or reveals a row.** The report is "unknown", and the host reads the timeline again. Picture and sound damage stay exact, because they are computed on the flattened film.

A selected row names the index that states it. An agent told about a selection inside `analysis` is pointed at `analysis/composition.timeline`.

Private films are converted by their owner with the same script, into new folders. Until then they do not open.

## Not in this proposal

- Writing artwork in the row grammar. An artwork file is a leaf that honors the same contract.
- Speed on a row. The surveyed formats put it beside the in-point, so the grammar leaves room for it.
- References to a network location or a registry.
- A connection between an overlay and a shot. Wrapping both in a composition gives the same result.

## Sources

Checked November 30, 2026 against primary documents. The [in-point survey](../research/video-editor/design-precedents.md#where-a-clips-in-point-lives) covers where trims are stored.

- **Video and motion.** [OTIO file format](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-file-format-specification.html) · [OTIO timeline structure](https://opentimelineio.readthedocs.io/en/latest/tutorials/otio-timeline-structure.html) · [FCPXML document type definition](https://developer.apple.com/documentation/professional-video-applications/document-type-definition) · [FCPXML conform-rate](https://developer.apple.com/documentation/professional-video-applications/conform-rate) · [After Effects CompItem](https://ae-scripting.docsforadobe.dev/item/compitem/) · [Lottie assets](https://lottie.github.io/lottie-spec/latest/specs/assets/) · [MLT XML](https://www.mltframework.org/docs/mltxml/) · [Kdenlive sequences](https://docs.kdenlive.org/en/cutting_and_assembling/sequence.html) · [Blender scene strips](https://docs.blender.org/manual/en/latest/video_editing/edit/montage/strips/scene.html)
- **Scene description.** [USD glossary](https://openusd.org/release/glossary.html) · [USD stage metadata](https://openusd.org/release/api/class_usd_stage.html) · [USD time and layer offsets](https://openusd.org/release/user_guides/time_and_animated_values.html) · [USD asset resolution](https://openusd.org/release/api/class_ar_resolver.html) · [USD instancing](https://openusd.org/release/api/_usd__page__scenegraph_instancing.html) · [USD asset structure guidelines](https://github.com/usd-wg/assets/blob/main/docs/asset-structure-guidelines.md)
- **Game authoring.** [Godot TSCN format](https://docs.godotengine.org/en/stable/engine_details/file_formats/tscn.html) · [Godot instancing](https://docs.godotengine.org/en/stable/getting_started/step_by_step/instancing.html) · [Godot UIDs](https://godotengine.org/article/uid-changes-coming-to-godot-4-4/) · [Unity prefab serialization](https://docs.unity.com/en-us/engine/current/manual/working-with-scenes/text-scene-format/yaml-prefab-serialization) · [Unity instance overrides](https://docs.unity.com/en-us/engine/current/manual/working-with-gameobjects/prefabs/override/prefab-instance-overrides) · [Unreal level instancing](https://dev.epicgames.com/documentation/en-us/unreal-engine/level-instancing-in-unreal-engine) · [Unreal redirectors](https://dev.epicgames.com/documentation/en-us/unreal-engine/asset-redirectors-in-unreal-engine)
- **Text-first units.** [Terraform modules](https://developer.hashicorp.com/terraform/language/modules) · [Cargo path dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html) · [Kustomize glossary](https://kubectl.docs.kubernetes.io/references/kustomize/glossary/) · [Compose include](https://docs.docker.com/compose/how-tos/multiple-compose-files/include/)
- **How models edit text.** [Aider edit formats](https://aider.chat/docs/benchmarks.html) · [Aider on code in JSON](https://aider.chat/2024/08/14/code-in-json.html) · [Aider unified diffs](https://aider.chat/docs/unified-diffs.html) · [Diff-XYZ](https://arxiv.org/abs/2510.12487) · [Anthropic on SWE-bench](https://www.anthropic.com/engineering/swe-bench-sonnet) · [Anthropic on tools for agents](https://www.anthropic.com/engineering/writing-tools-for-agents) · [AGENTS.md](https://agents.md/) · [llms.txt](https://llmstxt.org/)

Three points rest on weaker ground. Adobe's help pages could not be fetched, so After Effects' default for a nested composition's rate is read from its scripting reference. Godot's "editable children" and its cycle check were seen only in forum posts. The model studies used code and 2023 to 2025 models, not project files.
