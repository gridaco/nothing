#!/usr/bin/env bash
# Run from runtime/ with the release rig_frame probe and the generated review directory.
set -euo pipefail
out=${1:?expected review directory}
probe=target/release/examples/rig_frame
mkdir -p "$out/native"
render() {
    local scene=$1 first=$2 last=$3 name=${1##*/} frames
    frames=$(jot -s, "$((last - first + 1))" "$first")
    "$probe" "$out/$scene.nothing" --frames "$frames" --png 2>"$out/native/$name.log" |
        ffmpeg -v error -y -f image2pipe -framerate 24 -vcodec png -i - \
            -c:v libx264 -preset fast -crf 14 -pix_fmt yuv420p -movflags +faststart "$out/native/$name.mp4" \
            -pix_fmt rgba -f framemd5 "$out/native/$name.md5"
    test "$(grep -c '^0,' "$out/native/$name.md5")" -eq "$((last - first + 1))"
    echo "$scene $first..$last"
}
for play in cut fade cut-late fade-late; do
    start=76
    if [[ "$play" == *late ]]; then start=180; fi
    render actions/"$play" "$start" 255
    render actions/"$play-control" "$start" 255
    diff -q "$out/native/$play.md5" "$out/native/$play-control.md5"
done
render actions/march 180 255
render actions/ensemble 180 255
render performers/neutral 0 95
render performers/swapped 0 95
render helpers/fixed 196 240
render performers/arcade-pair 0 95
render helpers/cup 184 248
render helpers/cup-miss 184 248
render helpers/foot 12 60
render helpers/foot-stale 12 60
render helpers/aim 196 240
render helpers/aim-mirror 196 240
render helpers/pointer 0 95
render acting/duet 180 263
