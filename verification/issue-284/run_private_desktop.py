"""Run only the owned-window icon proof in a disposable local profile."""

import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile
import uuid

TEST = "application::small_icons::windows_test::authored_icons_on_owned_window"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native_test_exe", type=Path)
    args = parser.parse_args()
    exe = args.native_test_exe.resolve(strict=True)
    if not re.fullmatch(r"mederium_desktop-[0-9a-f]+\.exe", exe.name):
        parser.error("Provide the mederium-desktop library test executable emitted by Cargo")
    with tempfile.TemporaryDirectory(prefix="mederium-imp101-proof-") as outer:
        fixture = Path(outer) / f"mederium-imp101-{uuid.uuid4()}"
        fixture.mkdir()
        result = subprocess.run(
            [str(exe), TEST, "--ignored", "--exact", "--nocapture", "--test-threads=1"],
            env={**os.environ, "MEDERIUM_IMP101_WINDOW_FIXTURE": str(fixture)},
            check=False,
            timeout=90,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        print(result.stdout, end="", flush=True)
    print("isolated native window fixture removed")
    if result.returncode != 0:
        raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
