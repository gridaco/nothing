# Assets, examples, and fixtures

| Location | What belongs there |
| --- | --- |
| [Examples](../examples/README.md) | Editable films that open from a copy. Include authored files, an edit to try, review frame numbers, and asset provenance. Generate review frames and exports outside the example tree. |
| [Shared fixtures](../fixtures/README.md) | Small, stable test inputs with known properties. Track original inputs and one adjacent Python recipe per generated output. |
| `.local/` | Private sources, studies, trial edits, comparison exports, and device receipts. |

Share fixture fonts by relative symlink. Generate reproducible source media into an ignored directory and document the preparation command. Public example assets and test media require CC0 provenance. Record the author, source or generator, terms, and derived files. Free downloads and attribution alone do not establish CC0. Code, documentation, and reusable kernels use the repository's software license. Dependencies keep their own licenses. [CC0](../LICENSES/CC0-1.0.txt) · [Software license](../LICENSE)

The starter cover samples frame 0 of the base scene. The artwork and tap are original to this repository and dedicated to the public domain. A damped sine wave and seeded noise create the tap, packaged as one sixth of a second of stereo 48 kHz, 16-bit PCM WAV. [Starter film](../templates/blank/README.md) · [Sound cue](../templates/blank/assets/cue.wav) · [CC0 dedication](../LICENSES/CC0-1.0.txt)

[Afterglow](../examples/afterglow/README.md#source) is an original Nothing studio shot. Its geometry comes from [build.py](../examples/afterglow/build.py), its material layer and camera are authored in text, and all the artwork and renders are CC0. The [movie](media/afterglow/preview.mp4) is the 72-frame native export. [Frame 36](media/afterglow/poster.webp) and [the same frame after the color edit](media/afterglow/edit.webp) are lossless WebP conversions of the two Finals. Follow the example’s render steps and use `cwebp -lossless` on the two PNGs.

The [Pip lesson](character-motion.md) defines original shape artwork in XML. Its artwork and Nothing renders at [frame 12](media/pip/12.webp) and [frame 18](media/pip/18.webp) are dedicated to the public domain under [CC0](../LICENSES/CC0-1.0.txt). From `runtime/`, run `python3 tools/check-character-guide.py --previews check` with a built CLI, Metal and `dwebp` to compare the decoded frames. Use `--previews write` with `cwebp` to regenerate them losslessly.

[Wren](../examples/wren/README.md#source) and [Arcade V3](../examples/arcade/README.md#source) are original Nothing characters. The project dedicates its rights in both drawings, the films, their painted parts and rendered previews to the public domain under [CC0 1.0](../LICENSES/CC0-1.0.txt). Wren’s artwork lives in the XML. Arcade V3 uses 51 PNGs, including eight unchanged parts shared with the [original 30-layer study](../../ncf/rfcs/rig-primitives/README.md#artwork). The [film check](../tools/character-films.py) renders both timelines and their single-value edits.

The [independent character trials](authoring-trials/README.md) contain original XML artwork by two agents and two derived frames, [Moonrise](media/trials/moonrise.webp) and [Glowtip](media/trials/glowtip.webp), under CC0. Use `python3 tools/check-authoring-trials.py --previews` with Metal, FFmpeg and cwebp to regenerate and verify them.

The [media inventory](media.sha256) records hashes for reviewed assets. Update the entry after reviewing a changed asset's provenance. Compute the hash with `shasum -a 256 path/to/asset`. After staging, run `python3 tools/check-assets.py` from the root to check the inventory, local documentation links, and relative symlinks.

Builds, public examples, and normal regression suites must work without `.local/`. For a private film, run `just inspect .local/examples/my-cut` with the path to your project.
