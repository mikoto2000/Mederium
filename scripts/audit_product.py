"""Explicit public-package OSV audit; not part of ordinary offline tests."""
from pathlib import Path
import json
import urllib.request

root = Path(__file__).resolve().parents[1]
inventory = json.loads((root / "docs/verification/phase-1/licenses.json").read_text(encoding="utf-8-sig"))
packages = [(p["name"], p["version"]) for p in inventory["rust"]]
findings = []
for start in range(0, len(packages), 100):
    batch = packages[start:start + 100]
    request = urllib.request.Request("https://api.osv.dev/v1/querybatch",
        data=json.dumps({"queries": [{"package": {"name": n, "ecosystem": "crates.io"}, "version": v} for n, v in batch]}).encode(),
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=30) as response:
        result = json.load(response)
    if len(result["results"]) != len(batch):
        raise ValueError("Incomplete audit")
    for (name, version), item in zip(batch, result["results"]):
        if item.get("next_page_token"):
            raise ValueError("Audit requires pagination")
        if item.get("vulns"):
            findings.append({"name": name, "version": version, "advisories": item["vulns"]})
print(json.dumps({"source": "https://api.osv.dev/v1/querybatch", "date": "2026-11-28", "packages": len(packages), "findings": findings}, indent=2))
