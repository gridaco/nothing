"""Assemble a local review using the archived renders and source-edit reports."""
import json
from pathlib import Path
import sys

out = Path(sys.argv[1])
pictures = json.loads((out / "pictures.json").read_text())
edits = json.loads((out / "handoff.json").read_text())
for subject, readers in pictures.items():
    for row in readers.values():
        if row["mismatches"]:
            raise ValueError(f"inspect mismatches for {subject}")
    readers["source"] = edits[subject]
template = Path(__file__).with_suffix(".html").read_text()
(out / "review.html").write_text(template.replace("/* RESULTS */null", json.dumps(pictures)))
