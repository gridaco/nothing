# N4

N4 is the native video editing engine in [Nothing](../README.md). A film uses editable `.nothing` scenes, an optional composition timeline, and media assets. The CLI, SDL player, and Electron reference app open the same project. The contributor alpha targets Apple Silicon Macs with Metal.

## Run the first film

Install the Xcode Command Line Tools, Rust through [rustup](https://rustup.rs/), and Homebrew.

```sh
git clone https://github.com/gridaco/nothing.git
cd nothing/n4
brew install just ffmpeg sdl2 webp ninja
just demo
```

This opens **Route Card**. Scrub by dragging the timeline or press Space to play. [Engine build guide](engine/README.md#build-and-run)

For headless validation and export, run these commands from `n4/`:

```sh
just host-native
target/debug/n4 check examples/route-card
review=$(mktemp -d)
target/debug/n4 export examples/route-card --out "$review/film.mp4"
```

## Where to start

| Goal | Start here |
| --- | --- |
| Make a film with an agent | [Agent quickstart](llms.txt) · [Route Card](examples/route-card/README.md) · [Signal Atlas](examples/signal-atlas/README.md) |
| Animate a character | [Retime Wren’s wave](examples/wren/README.md) · [Reverse Arcade’s head turn](examples/arcade/README.md) · [Build a robot from shapes and direct two copies](docs/character-motion.md) |
| Paint a shape or bend an image | [Choose a still-image format](../ncf/spec/still-images.md) · [Place animated image footage](spec/image-formats.md#native-media-import) |
| Try an NCF technique | [Shape attachments in Tide Table](examples/tide-table/README.md) · [Paint stacks and text cutouts in Night Glass](examples/night-glass/README.md) |
| Browse and edit in a desktop window | [Electron reference app](hosts/electron/README.md) |
| Script or embed N4 | [Python and JavaScript authoring SDKs](../sdk/README.md) · [TypeScript editor kit](web/editor-kit/README.md) |
| Find projects or read the format | [Example catalog](examples/README.md) · [N4 project guide](format/spec/project-format.md) · [Timeline format](../timeline/spec/README.md) |
| Contribute to N4 | [Contributor guide](CONTRIBUTING.md) · [Public contracts](spec/README.md) |

Code and documentation use [Apache-2.0](LICENSE). Public example films and test media use [CC0](LICENSES/CC0-1.0.txt). See the [asset policy](docs/assets.md) before contributing media.
