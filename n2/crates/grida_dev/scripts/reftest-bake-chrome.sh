#!/usr/bin/env bash
# Thin wrapper around `cargo run -p grida_dev -- reftest bake`.
# Forwards all args, so e.g.:
#   reftest-bake-chrome.sh --filter masking/clipPath --concurrency 8
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec cargo run --manifest-path "$SCRIPT_DIR/../../../Cargo.toml" --release -p grida_dev -- reftest bake "$@"
