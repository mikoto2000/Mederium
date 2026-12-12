"""Hash earlier experiment evidence without opening any database for writing."""
import hashlib
import json
from pathlib import Path
import sys


def inventory(root):
    omitted = {"deps", "litert-deps", "__pycache__", ".venv"}
    files = {}
    for directory in sorted(root.glob("p3e-3b-*")):
        if directory.name.startswith("p3e-3b-model-comparison-e3-"):
            continue
        for path in sorted(directory.rglob("*")):
            relative = path.relative_to(root)
            if path.is_file() and not (omitted & set(relative.parts)):
                with path.open('rb') as stream:
                    files[relative.as_posix()] = hashlib.file_digest(stream, 'sha256').hexdigest()
    return files


if __name__ == "__main__":
    root, output = map(Path, sys.argv[1:3])
    entries = inventory(root)
    if output.exists():
        before = json.loads(output.read_bytes())
        changes = sorted(key for key in before.keys() | entries.keys() if before.get(key) != entries.get(key))
        print(json.dumps({"files": len(entries), "changes": changes}))
        sys.exit(bool(changes))
    with output.open("x", encoding="utf-8") as stream:
        json.dump(entries, stream, indent=2)
    print(len(entries))
