"""Independent Strict readback checks. Keep the hashes, never the artwork."""

import hashlib
import json
import os
import subprocess

from build_pair import require, save


def read_frames(stream, requests, painter):
    project = json.loads(stream.readline())
    width, height = project["size"]
    count = project["duration"]
    require(min(width, height, count, *project["fps"]) > 0, "invalid project dimensions")
    length = width * height * 4
    rows = []
    sequence = hashlib.sha256()
    for address in range(count) if requests is None else requests:
        row = json.loads(stream.readline())
        require(row["address"] == address and 0 <= address < count, "unexpected request")
        require(row["render"] == {"painter": painter, "fidelity": "raster"}
                and row["draft"] == row["preview"] == 0, "unexpected painter or fidelity")
        rgba = stream.read(length)
        require(len(rgba) == length, "truncated RGBA")
        digest = hashlib.sha256(rgba)
        sequence.update(digest.digest())
        row["rgba"] = digest.hexdigest()
        rows.append(row)
    release = json.loads(stream.readline())
    require(set(release) == {"idle_250ms", "closed_250ms", "closed_1000ms"}, "incomplete resource trace")
    require(not stream.read(1), "unexpected extra frame")
    samples = [project["open_bytes"], *(r["device_bytes"] for r in rows), *release.values()]
    return {"project": project, "rows": rows, "sequence": sequence.hexdigest(),
            "release": release, "sampled_max_bytes": max((x for x in samples if x is not None),
                                                         default=None)}


def capture(binary, project, requests, painter, dest):
    args = [binary, project]
    if requests is not None:
        args.extend(["--frames", ",".join(map(str, requests))])
    with dest.with_suffix(".err").open("xb") as err, subprocess.Popen(
        args, stderr=err, stdout=subprocess.PIPE,
        env={**os.environ, "NOTHING_SKIA_GPU": "0" if painter == "cpu" else "1"}
    ) as child:
        try:
            report = read_frames(child.stdout, requests, painter)
            require(child.wait() == 0, "failed readback")
        except BaseException:
            child.kill()
            raise
    save(dest, report)
    return report


def compare(reports):
    """Separate repeatability, equivalence, and work. Preserve the first counterexample."""
    first = {"A": {}, "B": {}}
    ordered = {"A": [], "B": []}
    results = {}
    metadata = None
    for side, label, report in reports:
        header = report["project"]
        current = {k: header[k] for k in ("size", "duration", "fps", "adapter")}
        require(metadata is None or metadata == current, "incompatible project or adapter")
        metadata = current
        for index, row in enumerate(report["rows"]):
            address = row["address"]
            visit = (f"{label}[{index}]", row)
            ordered[side].append(visit)
            if address in first[side]:
                compare_visit(results, side + "/" + side, first[side][address], visit)
            else:
                first[side][address] = visit
    require(ordered["A"] and len(ordered["A"]) == len(ordered["B"]), "unpaired visits")
    for left, right in zip(ordered["A"], ordered["B"]):
        require(left[1]["address"] == right[1]["address"], "different request order")
        compare_visit(results, "A/B", left, right)
    for outcome in results.values():
        different = outcome["differences"].keys()
        outcome["exact_output"] = ("contradicted" if {"rgba", "diagnostics", "render"} & different
                                   else "supported")
    return results


def compare_visit(results, kind, left, right):
    result = results.setdefault(kind, {"visits": 0, "differences": {}})
    result["visits"] += 1
    for field in ("rgba", "diagnostics", "render", "pitch", "gpu_paints"):
        if left[1][field] != right[1][field]:
            result["differences"].setdefault(field, [left[0], right[0], left[1]["address"]])
