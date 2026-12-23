"""Manage isolated evaluation trials with a maintainer-approved worker."""

import sys

if __name__ == "__main__":
    if sys.argv[1:2] == ["synthetic"]:
        from .synthetic import main

        raise SystemExit(main(sys.argv[2:]))

    from scripts.experiment_harness.__main__ import main

    raise SystemExit(main(managed=True))
