"""Run the fixed synthetic score.py with the reviewed material set."""

import hashlib
import json
import runpy
from pathlib import Path


def main():
    root = Path(__file__).parent
    index = json.loads((root / "index.json").read_bytes())
    for name, expected in index["files"].items():
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != expected:
            raise SystemExit("Fixed scoring material failed verification")
    runpy.run_path(str(root / "memory-comparison-phase3e3b" / "score.py"), run_name="__main__")


if __name__ == "__main__":
    main()
