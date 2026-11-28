"""Inventory locked dependency manifests. Does not install, execute or read keys."""
from pathlib import Path
import json
import tomllib

root = Path(__file__).resolve().parents[1]
registry = Path.home() / ".cargo/registry/src"
packages = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))["package"]
rust = []
for package in packages:
    if "source" not in package:
        continue
    paths = list(registry.glob(f"*/{package['name']}-{package['version']}/Cargo.toml"))
    manifest = tomllib.loads(paths[0].read_text(encoding="utf-8"))["package"] if paths else {}
    rust.append({"name": package["name"], "version": package["version"],
                 "license": manifest.get("license", "NOT-FETCHED"),
                 "rustVersion": manifest.get("rust-version", "unspecified")})
lock = json.loads((root / "package-lock.json").read_text(encoding="utf-8"))
javascript = [{"path": name, "version": value.get("version"), "license": value.get("license", "UNKNOWN")}
              for name, value in lock["packages"].items() if name]
print(json.dumps({"rust": rust, "javascript": javascript}, ensure_ascii=False, indent=2))
