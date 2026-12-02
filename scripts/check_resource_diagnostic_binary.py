"""Verify compile-time exclusion in the actual executable; never print binary bytes."""
import argparse
from pathlib import Path

MARKERS=(b"MEDERIUM_DIAGNOSTIC_TRACE", b"MederiumDiagnosticWriteFailed", b"diagnostic-0.jsonl")

def check(path, expected):
    data=Path(path).read_bytes()
    present=[marker in data or marker.decode("ascii").encode("utf-16-le") in data for marker in MARKERS]
    if expected=="normal" and any(present):
        raise SystemExit("FAIL normal executable contains DEV diagnostic markers")
    if expected=="diagnostic" and not all(present):
        raise SystemExit("FAIL diagnostic executable is missing its compiled writer")
    print("PASS actual executable diagnostic exclusion/selection: "+expected)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("executable",type=Path)
    p.add_argument("--expected",choices=["normal","diagnostic"],required=True)
    a=p.parse_args()
    check(a.executable,a.expected)
