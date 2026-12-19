"""Build the offline decision page and pin the source changes and scene contents."""
from base64 import b64encode
from hashlib import sha256
import json
from pathlib import Path
from subprocess import check_output
import sys
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def git(*args):
    return check_output(["git", *args], cwd=ROOT).decode().strip()


def manifest(out):
    # Unchanged reader sources and assets are identified by the base commit.
    paths = set(git("diff", "--name-only", "HEAD").splitlines())
    paths.update(git("ls-files", "--others", "--exclude-standard").splitlines())
    files = {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(paths)
             if name.startswith(("runtime/engine/", "runtime/format/", "n4/engine/", "n4/format/", "ncf/shared/motion/",
                                 "ncf/tools/ncf-preview/", "ncf/spec/vocabulary.tsv", "ncf/conformance/performances/"))
             and not name.endswith(".md") and (ROOT / name).is_file()}
    with ZipFile(out / "editable-scenes.zip") as archive:
        scenes = archive.read("SHA256SUMS").decode().splitlines()
    result = dict(base=git("rev-parse", "HEAD"), sources=files, scenes=scenes,
                  fixtures=git("-C", "third_party/externals/fixtures", "rev-parse", "HEAD"))
    result["candidate"] = sha256(json.dumps(result, sort_keys=True).encode()).hexdigest()
    result["outputs"] = {name: sha256((out / name).read_bytes()).hexdigest() for name in
                         ["character-motion.mp4", "editable-scenes.zip"]}
    (out / "manifest.json").write_text(json.dumps(result, indent=2) + "\n")
    return result["candidate"][:12]


out = Path(sys.argv[1])
pin = manifest(out)
media = {"reel": "character-motion.mp4", "bundle": "editable-scenes.zip"}
media.update({key: f"shots/{key}.mp4" for key in ["late", "missing", "unbound", "fixed"]})
data = {k: b64encode((out / v).read_bytes()).decode() for k, v in media.items()}
page = (HERE / "review.html").read_text().replace("@@PIN@@", pin)
page = page.replace("@@PARTS@@", (out / "shots/parts.json").read_text())
(out / "review.html").write_text(page.replace("@@DATA@@", json.dumps(data)))
print(pin)
