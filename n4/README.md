# N4

N4 is a native video editing engine incubating in [Grida’s nothing project](https://github.com/gridaco/nothing). A film is a folder of editable text and assets. The CLI, SDL player, and Electron reference app open the same project. The contributor alpha targets Apple Silicon Macs with Metal.

[![Signal Atlas at frame 42](examples/signal-atlas/poster.jpg)](examples/signal-atlas/preview.mp4)

## Run the first film

Install the Xcode Command Line Tools, Rust through [rustup](https://rustup.rs/), and Homebrew.

```sh
git clone --branch spikes https://github.com/gridaco/n4.git
cd n4
brew install just ffmpeg sdl2 webp
just demo
```

This opens **Signal Atlas**. Scrub by dragging the timeline, or press Space to play. See the [engine build guide](engine/README.md#build-and-run) for troubleshooting.

For headless validation and export, run these commands from the checkout:

```sh
just host-native
target/debug/n4 validate examples/signal-atlas
review=$(mktemp -d)
target/debug/n4 export examples/signal-atlas --out "$review/film.mp4"
```

## Where to start

| Goal | Start here |
| --- | --- |
| Make a film with an agent | [Agent quickstart](llms.txt) · [Signal Atlas template](examples/signal-atlas/README.md) |
| Browse and edit in a desktop window | [Electron reference app](hosts/electron/README.md) |
| Script or embed N4 | [Python authoring SDK](python/README.md) · [TypeScript editor kit](web/editor-kit/README.md) |
| Find projects or read the format | [Example catalog](examples/README.md) · [Film format](format/spec/project-format.md) |
| Contribute to N4 | [Contributor guide](CONTRIBUTING.md) · [Public contracts](spec/README.md) |

Code and documentation use [Apache-2.0](LICENSE). Public example films and test media use [CC0](LICENSES/CC0-1.0.txt). See the [asset policy](docs/assets.md) before contributing media.
