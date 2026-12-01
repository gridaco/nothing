#!/bin/zsh
# Launch the native review instrument from Finder or a terminal on macOS.
set -eu
repo_dir="${0:a:h:h:h}"
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$PATH"
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
# N4_CYCLES=1 adds the path-traced Final. It needs adapters/cycles/tools/provision.sh run once.
features="device-probe,native-decode${N4_CYCLES:+,cycles}"
(cd "$repo_dir/engine" && cargo build --locked --features "$features" --bin n4-player)
if (( $# )); then
  exec "$repo_dir/target/debug/n4-player" "$@"
fi
exec "$repo_dir/target/debug/n4-player" "$repo_dir/examples/signal-atlas"
