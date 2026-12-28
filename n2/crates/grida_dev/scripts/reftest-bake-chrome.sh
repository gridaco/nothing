#!/usr/bin/env bash
# Thin wrapper around `cargo run -p grida_dev -- reftest bake`.
# Forwards all args, so e.g.:
#   reftest-bake-chrome.sh --filter masking/clipPath --concurrency 8
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Keep relative arguments in the caller's directory and select Rust from N2.
toolchain="$(cd "$SCRIPT_DIR" && rustup show active-toolchain)" || exit 1
exec cargo "+${toolchain%% *}" run --locked --manifest-path "$SCRIPT_DIR/../../../Cargo.toml" --release -p grida_dev -- reftest bake "$@"
