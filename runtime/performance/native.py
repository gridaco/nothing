"""One uninterrupted macOS first-usable block. A receipt is never a verdict."""

import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time

from build_pair import HERE, output, require, save
from playback import score

FLAGS = ["--inspector", "--playback-trial", "--playback-start", "first-usable", "--mute-monitor"]
PLAYERS = {"nothing-player", "n4-player"}
RUNTIME_COMMANDS = PLAYERS | {"nothing", "nothing-host", "nothing-device", "n4", "n4-host", "n4-device"}


def compile_conditions(destination):
    subprocess.run(["clang", "-fobjc-arc", "-framework", "Foundation", "-framework",
                    "CoreGraphics", "-framework", "CoreAudio", HERE / "conditions.m",
                    "-o", destination], check=True)


def activity(snapshot, parent):
    jobs = []
    for line in snapshot.splitlines():
        pid, ppid, usage, command = line.split(None, 3)
        jobs.append((int(pid), int(ppid), float(usage), Path(command).name))
    player = next((pid for pid, ppid, _, name in jobs
                   if name in PLAYERS and ppid == parent), None)
    busy = decoders = 0
    for pid, ppid, usage, name in jobs:
        if pid == player:
            continue
        # PCM preparation spawns FFmpeg from the observed player. It is
        # measured work. Other players' decoders still invalidate the block.
        if name == "ffmpeg" and ppid == player:
            decoders += 1
        elif name in ("cargo", "clang", "rustc", "ninja", "ffmpeg", "verify_frames",
                      "frame_cost", "render_runtime_probe") or (
                name in RUNTIME_COMMANDS and usage > 20):
            busy += 1
    return player, busy, decoders


def observe(helper, parent=None):
    player, busy, decoders = activity(output("ps", "-axo", "pid=,ppid=,%cpu=,comm="), parent)
    state = json.loads(output(helper, *([str(player)] if player else [])))
    state["player_decoders"] = decoders
    power = output("pmset", "-g", "batt").splitlines()[0]
    state.update(at=time.time(), competing_jobs=busy,
                 power="ac" if "AC Power" in power else "battery" if "Battery Power" in power else None)
    return state


def eligible(state, power, baseline):
    require(state["power"] == power and not state["low_power"], "power condition")
    require(state["active"] and state["console"] and not state["locked"], "inactive display")
    require(state["thermal"] < 2 and not state["competing_jobs"], "thermal pressure or overlap")
    for key in ("display", "width", "height", "refresh", "output", "physical_hz"):
        require(state[key] == baseline[key], f"{key} changed during block")


def play(folder, helper, pair, project, order, power, timeout):
    baseline = observe(helper)
    save(folder / "before.json", baseline)
    eligible(baseline, power, baseline)
    scores = []
    window = None
    for index, side in enumerate(order, 1):
        tag = f"{index}{side}"
        report = folder / (tag + ".json")
        checkout = pair / side
        workspace = checkout / ("runtime" if (checkout / "runtime").is_dir() else "n4")
        # The evidence format saves this executable name even for a current build.
        args = ["/usr/bin/time", "-l", str(checkout / "n4-player"), str(project),
                *FLAGS, "--report", str(report)]
        save(folder / (tag + ".argv"), args)
        log = folder / (tag + ".err")
        with (folder / (tag + ".jsonl")).open("x") as observations:
            def sample(parent=None):
                state = observe(helper, parent)
                print(json.dumps(state), file=observations, flush=True)
                eligible(state, power, baseline)
                return state

            sample()
            visible = False
            deadline = time.monotonic() + timeout
            with log.open("x") as err, subprocess.Popen(
                args, cwd=workspace, stderr=err, stdout=err, start_new_session=True
            ) as child:
                try:
                    while child.poll() is None:
                        try:
                            child.wait(timeout=5 if visible else 1)
                        except subprocess.TimeoutExpired:
                            require(time.monotonic() < deadline, "playback timeout")
                            state = sample(child.pid)
                            if child.poll() is None:
                                observed = state.get("window")
                                if visible:
                                    require(observed, "player window disappeared")
                                if observed:
                                    window = window or observed
                                    require(window == observed, "player window resized")
                                    visible = True
                    require(child.returncode == 0, f"{tag} player failed")
                except BaseException:
                    if child.poll() is None:
                        try:
                            os.killpg(child.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                    raise
            sample()
            require(visible, "no visible player window observed")
        result = score(json.loads(report.read_text()))
        require(not result["delivery_issues"], f"{tag} delivery changed: {result['delivery_issues']}")
        for field, label in [("footprint_bytes", "peak memory footprint"),
                             ("max_rss_bytes", "maximum resident set size")]:
            match = re.search(r"(\d+)\s+" + label, log.read_text())
            result[field] = int(match[1]) if match else None
        scores.append({"run": tag, **result})
    for key in ("frames", "fps", "size", "drawable", "silent_mix", "diagnostic_codes"):
        require(all(r[key] == scores[0][key] for r in scores), f"unmatched {key}")
    return scores
