# Example films

These editable projects ship with the checkout. Each uses assets dedicated to CC0, and its paths, audio and project files resolve locally. Signal Atlas is the template to copy. The five short films after it each show one idea in five to eleven seconds.

| Film | The idea | What to try |
| --- | --- | --- |
| [Signal Atlas](signal-atlas/README.md) | A whole film to copy: shots, a nested edit, a shared sequence, camera cuts and sound. | [Copy the template and follow its agent guide](signal-atlas/AGENTS.md). Edit the orange transect in one sequence and see it change in both placements. Toggle the V2 status indicator. |
| [Kinetic headline](kinetic-headline/README.md) | A launch title. Colour passes are timed across the named parts of one paragraph. | Change the version to `2.10` and watch the passes cover the new digits. |
| [Product demo](product-demo/README.md) | An interface built from layers: a masked camera window, a typed reply, an anchored chip and a notification. | Shorten the answer and watch the reminder chip move up under it. |
| [Map explainer](map-explainer/README.md) | One plan seen through four cameras, with a travelling focus, a highlighter and a grid drawn street by street. | Delay one street of the grid, or turn the whole grid over the same fields. |
| [Print through type](print-through-type/README.md) | Footage drawn twice. A live headline opens the photograph onto a halftone print made by a project shader. | Change `RIDE` to `RUN`. Change the ink and paper at the top of the shader. |
| [Liquid glass](liquid-glass/README.md) | One keyed number drives a refracting material written for the project. | Stop the two bodies short of joining by changing four keys. |
| [Field Unit](field-unit/README.md) | An editable spatial product shot: a USD assembly, lighting, camera cuts and a live instrument display. | Inspect its assembly and display. Requires the OpenUSD build. |

Run `just projects` to list the public projects, `just demo` to open Signal Atlas, or `just viewer spikes/examples/map-explainer` to open any of them. `just examples-check` validates every one. Use `just viewer PATH` with a personal project under `.local/examples/` to open it in the same Electron harness.

## What a public example is

A public example is short and shows one idea well. It has a subject of its own, a frame worth looking at, and a specific edit for the reader to try, with the frames to compare. A whole film belongs here only when it is a template, as Signal Atlas is.

The examples are maintained with the engine. When the project format changes, every folder here is converted with it, and `just examples-check` is the first test of that conversion.

## Choosing a production recipe

Start from a technique that worked in a reference study. A kinetic headline can hand emphasis from one word to the next through timed offsets and color changes. An editorial explainer can draw a route across a textured map, cut in to a detail and keep the ink registered through a camera move. Both are good briefs for a public example. Use cleared source material, write the copy for the new subject, and give the contributor a specific edit to try. Judge the result by how well the motion reads and how naturally that edit works.

Three of the short films began this way. Kinetic headline, Product demo and Map explainer each follow the choreography of a private study of a published film, with a new subject, new copy, new pictures and public-domain type. The study and its source stay under `.local/`.

Public submissions need the editable project, source or reproducible generator, and an asset-by-asset origin and license. See the [contributor guide](../../CONTRIBUTING.md).

## Shared type

The short films set their type in Aileron and Seshat by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/) under CC0 1.0. Each font file states "No Rights Reserved" in its copyright field. Signal Atlas and Field Unit use N4 Grid Sans, which is drawn in this repository.
