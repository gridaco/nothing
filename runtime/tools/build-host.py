"""Build the Nothing checkout's native host and CLI."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--print-path", choices=("debug", "release"))
    args = parser.parse_args()

    os.chdir(Path(__file__).resolve().parents[1] / "engine")
    try:
        sdl = subprocess.run(["sdl2-config", "--prefix"], capture_output=True, text=True)
    except FileNotFoundError:
        sys.exit("sdl2-config not found. Install SDL2 and add sdl2-config to PATH.")
    if sdl.returncode:
        sys.stderr.write(sdl.stderr)
        return sdl.returncode
    env = os.environ.copy()
    library_paths = (str(Path(sdl.stdout.strip()) / "lib"), env.get("LIBRARY_PATH"))
    env["LIBRARY_PATH"] = os.pathsep.join(filter(None, library_paths))
    features = ["host-audio", "native-decode"]
    if env.get("NOTHING_3D") in ("n3", "n3-live"):
        features.append("n3")
    elif env.get("NOTHING_3D") == "cycles":
        features.append("cycles")
    command = [
        "cargo", "build", "--locked", "--features", ",".join(features),
        "--bin", "nothing-host", "--bin", "nothing",
    ]
    if args.print_path is None:
        os.execvpe(command[0], command, env)
    if args.print_path == "release":
        command.append("--release")
    command.append("--message-format=json-render-diagnostics")

    executable = None
    with subprocess.Popen(command, env=env, stdout=subprocess.PIPE, encoding="utf-8") as cargo:
        for line in cargo.stdout:
            try:
                message = json.loads(line)
            except json.JSONDecodeError:
                sys.stderr.write(line)
                continue
            if (
                isinstance(message, dict)
                and message.get("reason") == "compiler-artifact"
                and message["target"]["name"] == "nothing-host"
                and message.get("executable")
            ):
                executable = Path(message["executable"])
        status = cargo.wait()
    if status:
        return status
    if (
        executable is None or not executable.is_absolute()
        or not executable.is_file() or not os.access(executable, os.X_OK)
    ):
        sys.exit("Cargo did not report an executable path for nothing-host")
    print(executable)
    return 0


if __name__ == "__main__":
    sys.exit(main())
