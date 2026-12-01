set positional-arguments

# List canonical example projects from the repository root.
projects:
    @for project in examples/*/composition.timeline; do dirname "$project"; done

# Validate every canonical example. Build with OpenUSD first, or pass sdk-free to skip Field Unit.
examples-check mode="all":
    @for project in examples/*/composition.timeline; do \
        dir=$(dirname "$project"); \
        if [ "$1" = sdk-free ] && [ "$dir" = examples/field-unit ]; then continue; fi; \
        target/debug/n4 validate "$dir" > /dev/null && echo "ok  $dir" || { echo "bad $dir"; exit 1; }; \
    done

# Open the bundled eight-second motion example in the native viewer.
demo: (play (justfile_directory() / "examples/signal-atlas"))

# Open a project directory or file, relative to the caller's working directory.
[no-cd]
play project *args:
    @exec {{quote(justfile_directory() / "hosts/native/Play Timeline.command")}} "$@"

# Browse the authored timeline, property curves and the native movie in one window.
[no-cd]
inspect project *args:
    @exec {{quote(justfile_directory() / "hosts/native/Play Timeline.command")}} --inspector "$@"

# Trace the Final of a project's path-traced scenes into the user cache, e.g. just finish .local/examples/my-shot --frames 0..48
[no-cd]
finish project *args:
    @cd {{quote(justfile_directory() / "engine")}} && cargo build --locked --release --features cycles --bin n4
    @exec {{quote(justfile_directory() / "target/release/n4")}} finish "$@"

# Build the headless host and command-line renderer.
host-native:
    @cd engine && LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}" cargo build --locked --features host-audio,native-decode --bin n4-host --bin n4

# Watch a project without Electron. Prints a JSON line for each reload at the parked frame.
[no-cd]
watch-project project frame="0": host-native
    @exec node {{quote(justfile_directory() / "web/editor-kit/watch-project.mjs")}} "$@"

[private]
host-deps:
    @pnpm install --frozen-lockfile

# Build the native sidecar and the embeddable viewer harness.
host-build: host-native host-deps
    @pnpm run build

# Choose a project or open a path in the Electron harness, e.g. just editor examples/signal-atlas --frame=42
[no-cd]
editor project="" *args: host-build
    @project_arg="$1"; shift; if [ -n "$project_arg" ]; then project_path="$(realpath "$project_arg")" || exit; set -- "$project_path" "$@"; fi; cd {{quote(justfile_directory())}} && exec pnpm run start "$@"

# Run the class-level tests, real inspection fixtures and sidecar pixel-parity checks.
host-test: host-native host-deps
    @pnpm run typecheck && pnpm test && node --test web/editor-kit/test/timeline-native.ts && node web/editor-kit/test/native-contract.mjs && node --test web/editor-kit/test/native-watch.mjs web/editor-kit/test/native-editor.mjs web/editor-kit/test/native-compositions.mjs web/editor-kit/test/live-reload.mjs web/editor-kit/test/selective-invalidation.mjs

# Check a reused sequence, audio gain and camera cut against a fresh render.
test-invalidation: host-native host-deps
    @node --test web/editor-kit/test/selective-invalidation.mjs

# Regenerate shared test media from adjacent Python recipes.
fixtures:
    @python3 -B fixtures/prepare.py

[private]
fixtures-ready:
    @python3 -B fixtures/prepare.py --missing

# Exercise geometry, session commands and saved track state without a window.
editor-test: fixtures-ready
    @cargo test --locked -p n4-editor-hud
    @cd engine && LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}" cargo test --locked --features host-audio,native-decode --lib --test editor_cli --test editor_svg --test editor_tracks --test editor_placements --test compositions --test editor_geometry --test editor_autosave --test editor_outline --test editor_transform --test editor_size_meter --test editor_shared_transform --test editor_precision --test editor_keys --test marker_projection
