# Aperture

Nothing imports a machined lens mount and its floor from a separate [OpenUSD asset](studio/aperture.usda). The [shot](studio/main.nothing) supplies one perspective camera and three area lights. The mount's bore reveals the floor, and the softboxes reflect in the metal.

The [Apple silicon npm package](../../adapters/n3/README.md) includes the OpenUSD reader and N3. To use the native player from a checkout, set up the [OpenUSD SDK](../../adapters/openusd/PROFILE.md#local-sdk-and-tests) on an Apple silicon Mac. From `runtime/`, open the shot and wait for its title to show Final.

```sh
OPENUSD_DIR="$PWD/target/openusd-sdk" NOTHING_3D=n3 just inspect examples/aperture/studio/main.nothing
```

Render a fresh Final through the headless CLI.

```sh
OPENUSD_DIR="$PWD/target/openusd-sdk" cargo build --locked -p nothing-engine --features n3 --bin nothing
mkdir -p .local/aperture
target/debug/nothing render examples/aperture/studio/main.nothing \
  --frames 0 --final --out .local/aperture/final
```

The receipt should report `path_traced_final` equal to one. Edit the first light's `intensity` in the scene, then reopen or render into a fresh destination. Its reflection and contribution to the floor should change.

The namespaced studio is a Nothing trial for a standalone shot with a static pinhole camera. Scene lengths follow `meters-per-unit`. The core NCF vocabulary has its own release process. [Nothing spatial trial](../../spec/spatial-trial.md)

The original mesh and shot are dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt). Material colors live in the USD asset. The example uses no textures, fonts, or downloaded artwork.
