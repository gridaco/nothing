# N3 in Nothing

On Apple silicon, [N3](https://github.com/gridaco/N3) traces the light in
[standalone studio scenes](../../spec/spatial-trial.md). The default moving
picture is a raster Draft. Let the player rest on a frame to see progressive
N3 samples and then its Final. To see reflections and bounced light as the
camera moves, launch with `NOTHING_3D=n3-live`. Fine details can shimmer in
this mode. [Comparisons and measurements](../../docs/performance/n3.md)

## Try the published renderer

Start in the checkout’s `runtime/` directory with Node.js 24 on an Apple
silicon Mac with Metal. The macOS arm64 npm package includes the reader,
renderer and movie tools. The source checkout supplies the two example
scenes and their assets. Install into a fresh directory.

```sh
scenes="$PWD/examples"
review="$(mktemp -d)"
cd "$review"
npm install --save-exact libnothing@0.9.12
cli="$(node --input-type=module -e 'import {resolveRuntime} from "libnothing/runtime"; console.log(resolveRuntime().directory + "/nothing")')"
"$cli" render "$scenes/recorder/studio/main.nothing" --frames 0,59,119 --final --out recorder
"$cli" export "$scenes/aperture/studio/main.nothing" --out aperture.mp4
```

Open `recorder/001-f0059.png`. Each entry in `recorder/receipt.json` should
have `render.fidelity` equal to `final` and `trace.graphics.n3_final` equal
to one. Without `--final`, an uncached shot gives a Draft. For a live Draft
look for `n3_live`. A positive `n3_warmup` counts first views that needed
one fully shaded sample while material shaders were compiling.

Use `nothing render` on the `.nothing` shot that references the model.
The [OpenUSD reader](../openusd/PROFILE.md) still determines which models
can be imported. The spatial namespace remains experimental. The example
Recorder's screen is unbound. The drawing tests bind it through the engine
and leave the file alone. The Linux and Windows packages do not ship this
3D path.

## Build from source

From `runtime/`, follow the [engine setup](../../engine/README.md#build-and-run)
and [OpenUSD setup](../openusd/PROFILE.md#local-sdk-and-tests). Set
`OPENUSD_DIR` to the SDK root. N3 is a [pinned Rust dependency](Cargo.toml).
It needs no sibling checkout or Cycles installation.

```sh
export OPENUSD_DIR="$PWD/target/openusd-sdk"
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
NOTHING_3D=n3 just host-native
NOTHING_3D=n3-live NOTHING_FINAL_STORE="$(mktemp -d)" just inspect examples/recorder/studio/main.nothing
```

The process selects a backend once at launch. Use `--features n3` in Cargo.
A build with only N3 defaults to `n3`. A comparison build with both
`n3,cycles` defaults to `cycles` for existing reference runs. Select
`NOTHING_3D=n3`, `n3-live` or `cycles` explicitly when comparing them.
Both N3 choices have the same Final. An unavailable renderer or a rejected
material fails a required Final. A virtual adapter may support 2D and raster
pictures alone.

## What crosses the boundary

- Nothing evaluates time, poses, the vertical field of view and lights.
  It supplies right-handed, Y-up metres and a camera looking along local
  minus Z. N3 anchors GPU coordinates to the first nearby eye. Subtracting
  the current eye from the lights and placements in double precision makes
  the result independent of the first frame visited.
- Rigid parts and material slots group indexed triangles. Shapes, shader
  graphs and bindings stay resident across camera changes. The bridge
  preserves winding, normals and USD `st`. The rectangle emits along
  Nothing's `u × v`. The bridge reverses the second edge for N3.
- OpenPBR receives base colour, metalness, roughness, clearcoat and
  emission. Image inputs support diffuse, metallic, roughness and tangent
  normal maps with the imported colour space, channel, scale and bias.
  The specular workflow treats constant specular colour as reflectance
  at normal incidence. A separate baked occlusion map is unsupported.
  Errors identify the asset, prim and material slot.
- The [GPU pass](../../engine/src/render/gpu/n3.rs) uses N3's software
  ray traversal on the painter's Metal device and queue. Drawings are
  premultiplied sRGB textures. The texture view decodes them once.
  N3 borrows the submitted texture directly. Changing the binding or
  redrawing its pixels invalidates the scene. Only Cycles reads drawings
  back. A completed group still comes back to Nothing's Final store.
- A painted base covers the original colour before lighting. Unlit
  artwork bypasses the film curve. For an emissive display, camera rays
  see the authored emission and secondary rays see emission times glow.
  A separate artwork layer keeps drawing colours independent of exposure.
- Final starts a fresh sample history. It uses the authored sample count,
  eight bounces and a seed derived from the complete frame key. N3 has no
  Cycles indirect clamp in this integration. A two-pass spatial filter
  uses surface colour and normals. Half-size moving views use four passes.
  Neither filter blends neighbouring frames. Nothing applies exposure and
  its highlight curve once and preserves coverage.
- The store separates N3's revision and recipe from the existing Cycles
  keys. Only completed pictures enter it. Cancellation is checked between
  GPU submissions of at most four samples. A cancelled trace can keep
  resident geometry for the next frame. A new device owns new bindings.
  Movie export can reuse a finished group across workers.

## Check the integration

Use a fresh store for each transport test. These device checks run on a
physical Apple silicon Mac. They also need the movie encoder on PATH.

```sh
cargo test --locked -p nothing-spatial-n3
for mode in n3 n3-live; do
  NOTHING_3D=$mode cargo test --locked --release -p nothing-engine \
    --features n3,host-audio,native-decode --lib spatial::tests::n3:: \
    -- --ignored --test-threads=1 --nocapture
  NOTHING_3D=$mode NOTHING_FINAL_STORE="$(mktemp -d)" \
    cargo test --locked --release -p nothing-engine \
    --features n3,host-audio,native-decode --test spatial_studio -- --ignored --nocapture
done
```

For the red and blue screen captures set `NOTHING_N3_STUDY` to a fresh
empty directory for one device test run. The [known answers](../../engine/src/render/gpu/spatial/tests/n3.rs)
exercise linear light, alpha, texture replacement, slot errors, one-sided
lighting, camera order, cancellation and export. The [player test](../../engine/tests/spatial_studio.rs)
changes the frame during refinement and reopens the completed frame.
Use the [Cycles checks](../cycles/README.md#qualify-the-integration) for
the independent comparison.
