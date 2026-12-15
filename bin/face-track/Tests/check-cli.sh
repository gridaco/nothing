#!/bin/bash
set -euo pipefail

binary=${1:-.build/debug/ncf-track}

# Force file mode even if an option stops being recognized or validated.
# A missing image would fail with status 1 after parsing, not usage error 64.
"$binary" --image nonexistent.png --help | grep -F 'usage: ncf-track'

expect_usage_error() {
    local message status=0
    message=$("$binary" --image nonexistent.png "$@" 2>&1) || status=$?
    if [[ $status != 64 || $message != *"$1"* ]]; then
        echo "Expected a usage error for $*, got status $status: $message" >&2
        exit 1
    fi
}

expect_usage_error --calib-start 2 --calib-end 1
expect_usage_error --calib-start nan
expect_usage_error --calib-end inf
expect_usage_error --voice-gate nan
expect_usage_error --out take.jsonl
expect_usage_error --video take.mov
for rate in 0 -1 nan inf 1e-200 1e300; do
    expect_usage_error --rate "$rate"
done
