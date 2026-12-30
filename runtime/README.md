# Nothing native engine

The native engine in [Nothing](../README.md) opens standalone `.nothing`
scenes and films. A film’s `.timeline` index arranges editable scenes and
media on tracks. The `nothing` CLI, SDL player, and Electron reference app work
with the same project files. The contributor setup below targets Apple
Silicon Macs with Metal. [Source-build quickstart](https://nothing.graphics/docs/quickstart)

## Run the first film

Install the Xcode Command Line Tools, Rust through [rustup](https://rustup.rs/), and Homebrew.

```sh
git clone https://github.com/gridaco/nothing.git
cd nothing/runtime
brew install just ffmpeg sdl2 webp
just demo
```

This opens **Route Card**. Scrub by dragging the timeline or press Space to play. [Engine build guide](engine/README.md#build-and-run)

For headless validation and export, run these commands from `runtime/`:

```sh
just host-native
target/debug/nothing check examples/route-card
review=$(mktemp -d)
target/debug/nothing export examples/route-card --out "$review/film.mp4"
```

For a 3D shot on Apple silicon, start with [Afterglow](examples/afterglow/README.md).
[N3](adapters/n3/README.md) lights the moving preview and the export.
The macOS arm64 runtime on npm includes the OpenUSD reader and N3.

## Where to start

| Goal | Start here |
| --- | --- |
| Make a film with an agent | [Agent quickstart](llms.txt) · [Route Card](examples/route-card/README.md) · [Signal Atlas](examples/signal-atlas/README.md) |
| Animate a character | [Retime Wren’s wave](examples/wren/README.md) · [Reverse Arcade’s head turn](examples/arcade/README.md) · [Build a robot from shapes and direct two copies](docs/character-motion.md) |
| Paint a shape or bend an image | [Choose a still-image format](../ncf/spec/still-images.md) · [Place animated image footage](spec/image-formats.md#native-media-import) |
| Try an NCF technique | [Shape attachments in Tide Table](examples/tide-table/README.md) · [Paint stacks and text cutouts in Night Glass](examples/night-glass/README.md) |
| Browse and edit in a desktop window | [Electron reference app](hosts/electron/README.md) |
| Script or embed Nothing | [Python and TypeScript SDK manual](https://nothing.graphics/docs/sdk) · [SDK source](../sdk/README.md) · [TypeScript editor kit](web/editor-kit/README.md) |
| Find projects or read the format | [Example catalog](examples/README.md) · [Film project guide](format/spec/project-format.md) · [Timeline format](../timeline/spec/README.md) |
| Contribute to the native engine | [Contributor guide](CONTRIBUTING.md) · [Public contracts](spec/README.md) |

Code and documentation use [Apache-2.0](LICENSE). Public example films and test media use [CC0](LICENSES/CC0-1.0.txt). See the [asset policy](docs/assets.md) before contributing media.
