"""Package editable scenes, extract to an empty directory and ask both readers to paint them."""
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED
from hashlib import sha256
from subprocess import check_output, run, DEVNULL
import json
import sys

NCF = Path(__file__).resolve().parents[3]
PREVIEW = NCF / "target/release/ncf-preview"
NATIVE = NCF.parent / "runtime/target/release/examples/rig_cases"
FRAMES = {
    "actions": {"march": 216, "signal": 216, "ensemble": 222},
    "helpers": {"cup": 241, "cup-miss": 241, "foot": 26, "foot-stale": 26,
                "foot-reference": 26, "aim": 217, "aim-mirror": 217,
                "fixed": 217, "pointer": 48, "half": 1},
    "performers": dict.fromkeys(["arcade-pair", "neutral", "swapped", "arcade"], 68),
    "acting": {"action": 210, "duet": 210},
}
for name in ["cut", "fade", "cut-late", "fade-late"]:
    for suffix in ["", "-control"]:
        FRAMES["actions"][name + suffix] = 222 if "late" in name else 216


def verify(scene, frame):
    run([PREVIEW, scene, "--frame", str(frame), "--png"], check=True, stdout=DEVNULL)
    probe = dict(frame=frame, shapes=[], pixels=[[8, 8]], render=True)
    request = dict(path=str(scene), sets=[], headless=True, probes=[probe])
    result = json.loads(check_output([NATIVE], input=json.dumps(request) + "\n", text=True))
    assert "results" in result and "pixels" in result["results"][0], (scene, result)


def main(out):
    scenes = {out / folder / (stem + ".nothing"): f
              for folder, times in FRAMES.items() for stem, f in times.items()}
    files = {str(p.relative_to(out)): p.read_bytes() for p in
             [*scenes, *sorted((out / "performers/art").glob("*.png"))]}
    files["README.txt"] = (Path(__file__).with_name("scenes.txt")).read_bytes()
    files["SHA256SUMS"] = "".join(f"{sha256(b).hexdigest()}  {n}\n"
                                  for n, b in sorted(files.items())).encode()
    bundle = out / "editable-scenes.zip"
    with ZipFile(bundle, "w", ZIP_DEFLATED) as dst:
        for name, data in files.items():
            dst.writestr(name, data)
    with TemporaryDirectory() as directory, ZipFile(bundle) as archive:
        root = Path(directory)
        archive.extractall(root)
        for name, data in files.items():
            assert (root / name).read_bytes() == data
        for path, f in scenes.items():
            name = path.relative_to(out)
            verify(root / name, f)
            print(name, f, flush=True)
        print(f"Both readers painted {len(scenes)} freshly extracted scenes.")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
