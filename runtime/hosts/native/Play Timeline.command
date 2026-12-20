#!/bin/zsh
# Launch the native review instrument from Finder or a terminal on macOS.
set -eu
repo_dir="${0:a:h:h:h}"
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$PATH"
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
# NOTHING_CYCLES=1 adds the path-traced Final. Provision ../libs/cycles-rs before building.
features="device-probe,native-decode${NOTHING_CYCLES:+,cycles}"
(cd "$repo_dir/engine" && cargo build --locked --features "$features" --bin nothing-player)
if (( $# )); then
  exec "$repo_dir/target/debug/nothing-player" "$@"
fi
exec "$repo_dir/target/debug/nothing-player" "$repo_dir/examples/route-card"
