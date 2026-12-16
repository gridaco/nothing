"""Score native first-usable receipts independently of the player's summaries."""

import json
import math
from pathlib import Path
import statistics
import sys

from build_pair import require


def natural(value):
    return type(value) is int and value >= 0


def delivery(trace, rows):
    """Validate the pictures actually uploaded by this BestEffort player."""
    require(trace.get("schema") == 2, "legacy trace lacks effective delivery evidence")
    pictures, opening = trace["pictures"], trace["opening_pictures"]
    size, drawable = trace["project_size"], trace["drawable_sizes"]
    require(natural(opening) and opening and len(pictures) == opening + len(rows),
            "incomplete picture history")
    for dimensions in [size, *drawable]:
        require(len(dimensions) == 2 and all(natural(n) and n for n in dimensions),
                "invalid dimensions")
    require(drawable, "missing drawable")
    issues = {}
    notices = set()
    if len(drawable) != 1:
        issues["drawable changed"] = drawable
    for i, picture in enumerate(pictures):
        address = 0 if i < opening else rows[i - opening][1]
        require(picture["frame"] == address, "render and presentation disagree")
        require(type(picture["cached"]) is bool, "unknown cache state")
        if picture["render"] != {"painter": "gpu", "fidelity": "raster"}:
            issues.setdefault("unexpected painter or fidelity", i)
        # Cache hits have a real texture but do no new rendering or readback.
        target = None if picture["cached"] else size
        if picture["size"] != size or picture["target"] != target or picture["readback"] != target:
            issues.setdefault("unexpected target", i)
        for diagnostic in picture["diagnostics"]:
            notices.add(diagnostic["code"])
            if diagnostic.get("recovery"):
                issues.setdefault("render recovery", i)
    return {"size": size, "drawable": drawable[0], "diagnostic_codes": sorted(notices),
            "delivery_issues": issues}


def score(report):
    trace = report["playback_trace"]
    audio = trace["audio"]
    count = report["project_frames"]
    num, den = report["fps"]
    require(all(natural(n) and n for n in (count, num, den)), "invalid timeline")
    delivered = audio["delivered_sample_frames"]
    starved = audio["starved_sample_frames"]
    silent = audio["silent_mix"]
    require(all(natural(n) for n in (delivered, starved, trace["picture_hold_audio_samples"]))
            and type(silent) is bool and not (silent and starved), "invalid audio counters")
    require(report["video_driver"] == "cocoa" and report["audio_driver"] == "coreaudio"
            and audio["monitor_muted"] is True and "inspector" in report,
            "unexpected playback configuration")
    require(trace["trigger"] == "first-usable" and
            0 <= trace["thumbnails_at_play"] <= trace["thumbnails_expected"] == min(20, count),
            "unexpected start condition")
    rows = trace["presents_us_frame_cursor_audio_sample_wants_play"]
    end = trace["space_to_parked_end_us"]
    require(rows and rows[0][1:] == [0, 0, 0, True] and natural(end)
            and rows[0][0] == trace["space_to_first_play_picture_us"], "invalid playback origin")
    pictures = delivery(trace, rows)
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
    # Find the next distinct picture in one reverse pass, including parked EOF.
    until = [end] * len(rows)
    for i in range(len(rows) - 2, -1, -1):
        until[i] = until[i + 1] if rows[i][1] == rows[i + 1][1] else rows[i + 1][0]
    for index, (us, f, cursor, sample, playing) in enumerate(rows):
        after = rows[index + 1][0] if index + 1 < len(rows) else end
        require(all(natural(n) for n in (us, f, cursor, sample)) and us <= after <= end
                and f < count and cursor < count and type(playing) is bool, "invalid presentation")
        require(sample <= delivered, "callback advanced beyond delivery")
        require(index == 0 or rows[index - 1][1] <= f, "reversed address")
        if not playing:
            require(index == len(rows) - 1, "parked before EOF")
            continue
        if f in played:
            duplicates += 1
            continue
        played[f] = (us, boundary(f) <= sample < boundary(f + 1),
                     (us - origin) * num < (f + 1) * den * 1_000_000, until[index] - us,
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
        **pictures, "frames": count, "fps": [num, den], "playing": len(points),
        "silent_mix": silent, "delivery_delta_samples": delivered - boundary(count),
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
        "expected_samples": boundary(count), "delivered": delivered,
        "starved": starved, "hold_samples": trace["picture_hold_audio_samples"],
    }


if __name__ == "__main__":
    for path in sys.argv[1:]:
        print(json.dumps(score(json.loads(Path(path).read_text())), allow_nan=False))
