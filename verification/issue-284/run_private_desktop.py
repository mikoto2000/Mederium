"""Run only the owned-window icon proof in a disposable local profile."""

import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile
import uuid

TEST = "application::small_icons::windows_test::authored_icons_on_owned_window"
ONE_PASS = re.compile(
    r"^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured;", re.MULTILINE
)


def run_libtest(exe, *arguments, env=None):
    return subprocess.run(
        [str(exe), TEST, "--ignored", "--exact", "--color", "never", *arguments],
        env=env,
        check=False,
        timeout=90,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        creationflags=subprocess.CREATE_NO_WINDOW,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native_test_exe", type=Path)
    args = parser.parse_args()
    exe = args.native_test_exe.resolve(strict=True)
    if not re.fullmatch(r"mederium_desktop-[0-9a-f]+\.exe", exe.name):
        parser.error("Provide the mederium-desktop library test executable emitted by Cargo")

    listing = run_libtest(exe, "--list")
    if listing.returncode != 0:
        print(listing.stdout, end="", flush=True)
        raise SystemExit(listing.returncode)
    if listing.stdout.splitlines().count(f"{TEST}: test") != 1:
        raise SystemExit(f"Required test not found exactly once: {TEST}")

    with tempfile.TemporaryDirectory(prefix="mederium-imp101-proof-") as outer:
        fixture = Path(outer) / f"mederium-imp101-{uuid.uuid4()}"
        fixture.mkdir()
        result = run_libtest(
            exe,
            "--nocapture",
            "--test-threads=1",
            env={**os.environ, "MEDERIUM_IMP101_WINDOW_FIXTURE": str(fixture)},
        )
        print(result.stdout, end="", flush=True)
    print("isolated native window fixture removed")
    if result.returncode != 0:
        raise SystemExit(result.returncode)
    if not ONE_PASS.search(result.stdout):
        raise SystemExit(f"Expected exactly one passing test: {TEST}")


if __name__ == "__main__":
    main()
