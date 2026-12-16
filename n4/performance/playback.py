"""Score native first-usable receipts independently of the player's summaries."""

import json
import math
from pathlib import Path
import statistics
import sys

from build_pair import require


def score(report):
    trace = report["playback_trace"]
    audio = trace["audio"]
    count = report["project_frames"]
    num, den = report["fps"]
    require(min(count, num, den) > 0, "invalid timeline")
    require(report["video_driver"] == "cocoa" and report["audio_driver"] == "coreaudio"
            and audio["monitor_muted"] is True and "inspector" in report,
            "unexpected playback configuration")
    require(trace["trigger"] == "first-usable" and
            0 <= trace["thumbnails_at_play"] <= trace["thumbnails_expected"] == min(20, count),
            "unexpected start condition")
    rows = trace["presents_us_frame_cursor_audio_sample_wants_play"]
    end = trace["space_to_parked_end_us"]
    require(rows and rows[0][4] and rows[0][0] == trace["space_to_first_play_picture_us"],
            "invalid playback origin")
    origin = rows[0][0]
    require(report["last_displayed_frame"] == report["last_requested_frame"] == count - 1
            and rows[-1][1] == count - 1
            and trace["final_picture_arrived_while_parked"] == (not rows[-1][4]),
            "incomplete or contradictory EOF")

    def boundary(frame):
        return (frame * den * 48000 + num // 2) // num

    # Only the first playing presentation of an address earns credit.
    played = {}
    duplicates = 0
    for index, (us, f, cursor, sample, playing) in enumerate(rows):
        after = rows[index + 1][0] if index + 1 < len(rows) else end
        require(0 <= us <= after <= end and 0 <= f < count and 0 <= cursor < count
                and sample >= 0 and type(playing) is bool, "invalid presentation")
        require(index == 0 or rows[index - 1][1] <= f, "reversed address")
        if not playing:
            require(index == len(rows) - 1, "parked before EOF")
            continue
        if f in played:
            duplicates += 1
            continue
        played[f] = (us, boundary(f) <= sample < boundary(f + 1),
                     (us - origin) * num < (f + 1) * den * 1_000_000, after - us,
                     (us - origin) / 1000 - sample / 48)

    start = 0
    for shot in trace["shots"]:
        lo, hi = shot["span"]
        require(start == lo < hi <= count, "invalid shot partition")
        subset = [played[f] for f in range(lo, hi) if f in played]
        expected = {"presented_during_play": len(subset),
                    "within_audio_slot": sum(x[1] for x in subset),
                    "by_wall_deadline": sum(x[2] for x in subset),
                    "longest_picture_hold_us": max((x[3] for x in subset), default=0)}
        for field, value in expected.items():
            require(shot[field] == value, f"shot {lo} disagrees on {field}")
        start = hi
    require(start == count, "incomplete shot partition")

    points = list(played.values())
    gaps = sorted(b[0] - a[0] for a, b in zip(points, points[1:]))
    return {
        "frames": count, "fps": [num, den], "playing": len(points),
        "missing": count - len(points), "duplicates": duplicates,
        "in_slot": sum(p[1] for p in points), "on_wall": sum(p[2] for p in points),
        "parked_eof": not rows[-1][4], "first_picture_ms": report["project_open_to_first_picture_ms"],
        "open_to_play_ms": trace["project_open_to_play_ms"], "thumbnails": trace["thumbnails_at_play"],
        "first_play_us": origin, "end_us": end,
        "overrun_us": end - origin - count * den * 1_000_000 / num,
        "gap_us_p50_p95_max": [statistics.median(gaps), gaps[math.ceil(.95 * len(gaps)) - 1],
                                gaps[-1]] if gaps else [],
        "max_hold_us": max(p[3] for p in points),
        "gap_two_periods": sum(g * num >= 2_000_000 * den for g in gaps),
        "lag_ms_first_last": [points[0][4], points[-1][4]],
        "cursor_mismatches": sum(f != cursor for _, f, cursor, _, play in rows if play),
        "audio_reversals": sum(a[3] > b[3] for a, b in zip(rows, rows[1:])),
        "expected_samples": boundary(count), "delivered": audio["delivered_sample_frames"],
        "starved": audio["starved_sample_frames"], "hold_samples": trace["picture_hold_audio_samples"],
    }


if __name__ == "__main__":
    for path in sys.argv[1:]:
        print(json.dumps(score(json.loads(Path(path).read_text())), allow_nan=False))
