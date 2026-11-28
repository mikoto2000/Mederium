"""Lockfile license/MSRV inventory from fetched registry manifests; no user data."""
import glob
import json
import sys
import tomllib
from pathlib import Path
root=Path(__file__).parent
registries=Path.home()/'.cargo/registry/src'
rows=[]
for probe in ('native','tauri-security'):
    lock=tomllib.loads((root/probe/'Cargo.lock').read_text())
    for package in lock['package']:
        if 'source' not in package: continue
        matches=list(registries.glob(f"*/{package['name']}-{package['version']}/Cargo.toml"))
        meta=tomllib.loads(matches[0].read_text())['package'] if matches else {}
        rows.append({'probe':probe,'name':package['name'],'version':package['version'],
                     'license':meta.get('license','NOT-FETCHED'),
                     'rust_version':meta.get('rust-version','unspecified')})
print(json.dumps(rows,ensure_ascii=False,indent=2))
