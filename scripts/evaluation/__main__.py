"""Manage isolated evaluation trials with a maintainer-approved worker."""

from scripts.experiment_harness.__main__ import main

if __name__ == "__main__":
    raise SystemExit(main(managed=True))
