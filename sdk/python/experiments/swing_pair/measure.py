"""Count spring::advance calls in a scratch build. Run in runtime/ after building the probe."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path.cwd().parent
PROBE = Path("sdk/python/experiments/swing_pair")
TOKEN = "M10C_ADVANCE"
ORDER = [0, 7, 0, 24, 4, 1, 20, 0]


def stage(tmp):
    for name in [
        "rust-toolchain.toml",
        "runtime/format",
        "ncf/shared",
        "ncf/spec/vocabulary.tsv",
        "ncf/conformance/springs/01-step.nothing",
        "ncf/Cargo.lock",
        "ncf/rust-toolchain.toml",
        PROBE / "main.rs",
        PROBE / "tests.rs",
        PROBE / "Cargo.toml",
        PROBE / "Cargo.lock",
    ]:
        src, dst = ROOT / name, tmp / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        (shutil.copytree if src.is_dir() else shutil.copy2)(src, dst)
    workspace = (ROOT / "ncf/Cargo.toml").read_text()
    (tmp / "ncf/Cargo.toml").write_text(workspace.replace(', "tools/ncf-preview"', ""))
    (tmp / "runtime/Cargo.toml").write_text('[workspace]\nresolver = "3"\nmembers = ["format"]\n')
    spring = tmp / "ncf/shared/motion/src/sample/spring.rs"
    src = spring.read_text()
    (anchor,) = [line for line in src.splitlines() if line.startswith("pub(super) fn advance(")]
    assert anchor.endswith("{")
    hook = f'\n    if std::env::var_os("{TOKEN}").is_some() {{ eprintln!("{TOKEN}"); }}'
    spring.write_text(src.replace(anchor, anchor + hook))


def observe(command, cwd):
    result = subprocess.run(command, cwd=cwd, capture_output=True, env={**os.environ, TOKEN: "1"})
    if result.returncode:
        raise RuntimeError(result.stderr.decode())
    return result.stdout, result.stderr.splitlines().count(TOKEN.encode())


def control(tmp):
    # 1 s cold, seek to 1/24 s cached, read 1/24 s fresh, then base.
    command = [
        "cargo",
        "test",
        "--offline",
        "--target-dir",
        tmp / "target",
        "-p",
        "ncf-motion",
        "--test",
        "evaluation",
        "--",
        "--exact",
        "--nocapture",
        "seeking_back_into_a_shared_spring_run_agrees_with_a_cold_sample",
    ]
    output, count = observe(command, tmp / "ncf")
    assert b"1 passed" in output and count == 240 + 10, (output, count)
    return count


def measure(tmp, case):
    binary = tmp / "target/debug/swing-pair"
    full, total = observe([binary, case, "full"], tmp)
    source = json.loads(full)
    assert total == 480 and len(source["readings"]) == 49

    def batch(frames):
        # Independent checks for this 24 fps fixture, with ten steps per frame.
        expected = {
            "shared": 10 * (24 + max(frames)),
            "split": 10 * (28 + 2 * max(frames)),
            "fresh": 10 * (28 * len(frames) + 2 * sum(frames)),
        }
        counts, outputs = {}, set()
        for mode in expected:
            raw, counts[mode] = observe([binary, case, mode, *map(str, frames)], tmp)
            outputs.add(raw)
        assert counts == expected, (case, frames, counts, expected)
        assert len(outputs) == 1, (case, frames)
        data = json.loads(outputs.pop())
        assert data["revision"] == source["revision"]
        assert len(data["readings"]) == 2 * len(frames)
        for row in data["readings"]:
            untrimmed = source["readings"][row["source_frame"]]
            assert row["after_spring"] == untrimmed["after_spring"]
        return counts

    # Start each prefix in a new process so the probe can remain unchanged.
    prefixes = [batch(ORDER[:end]) for end in range(1, len(ORDER) + 1)]
    return {
        "revision": source["revision"],
        "full": total,
        "prefixes": {k: [p[k] for p in prefixes] for k in prefixes[0]},
        "playback": batch(range(25)),
    }


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    cases = Path(sys.argv[1]).resolve()
    out = cases.parent / "counts"
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as directory:
        tmp = Path(directory)
        stage(tmp)
        report = {"control": control(tmp), "order": ORDER}
        subprocess.run(
            ["cargo", "build", "--locked", "--offline", "--target-dir", tmp / "target"],
            cwd=tmp / PROBE,
            check=True,
        )
        for name in ("step", "rest"):
            case = shutil.copytree(cases / name, tmp / "cases" / name)
            report[name] = measure(tmp, case)
        assert report["step"]["revision"] != report["rest"]["revision"]
        print(json.dumps(report, indent=2))
