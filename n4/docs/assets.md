# Assets, examples, and fixtures

| Location | What belongs there |
| --- | --- |
| [Examples](../examples/README.md) | Editable films that open from a copy. Include authored files, an edit to try, review frame numbers, and asset provenance. Generate review frames and exports outside the example tree. |
| [Shared fixtures](../fixtures/README.md) | Small, stable test inputs with known properties. Track original inputs and one adjacent Python recipe per generated output. |
| `.local/` | Private sources, studies, trial edits, comparison exports, and device receipts. |

Share fixture fonts by relative symlink. Generate reproducible source media into an ignored directory and document the preparation command. Public example assets and test media require CC0 provenance. Record the author, source or generator, terms, and derived files. Free downloads and attribution alone do not establish CC0. Code, documentation, and reusable kernels use the repository's software license. Dependencies keep their own licenses. [CC0](../LICENSES/CC0-1.0.txt) · [Software license](../LICENSE)

The starter cover samples frame 0 of the base scene. The artwork and tap are original to this repository and dedicated to the public domain. A damped sine wave and seeded noise create the tap, packaged as one sixth of a second of stereo 48 kHz, 16-bit PCM WAV. [Starter film](../templates/blank/README.md) · [Sound cue](../templates/blank/assets/cue.wav) · [CC0 dedication](../LICENSES/CC0-1.0.txt)

The [media inventory](media.sha256) records hashes for reviewed assets. Update the entry after reviewing a changed asset's provenance. Compute the hash with `shasum -a 256 path/to/asset`. After staging, run `python3 tools/check-assets.py` from the root to check the inventory, local documentation links, and relative symlinks.

Builds, public examples, and normal regression suites must work without `.local/`. For a private film, run `just inspect .local/examples/my-cut` with the path to your project.
