#!/bin/zsh
# Launch the native review instrument from Finder or a terminal on macOS.
set -eu
repo_dir="${0:a:h:h:h}"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
# Select N3 on Apple silicon. The Cycles control needs ../libs/cycles-rs.
features="device-probe,native-decode${NOTHING_CYCLES:+,cycles}"
case "${NOTHING_3D:-}" in
  n3|n3-live) features="$features,n3" ;;
  cycles) [[ -n "${NOTHING_CYCLES:-}" ]] || features="$features,cycles" ;;
esac
(cd "$repo_dir/engine" && cargo build --locked --features "$features" --bin nothing-player)
if (( $# )); then
  exec "$repo_dir/target/debug/nothing-player" "$@"
fi
exec "$repo_dir/target/debug/nothing-player" "$repo_dir/examples/route-card"
