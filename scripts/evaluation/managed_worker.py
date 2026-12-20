"""Pin the approved local worker before querying its existing contract."""

import hashlib
import os
import re
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass, field
from pathlib import Path
from typing import BinaryIO

from scripts.experiment_harness.artifacts import check
from scripts.experiment_harness.core import HarnessError, read_json
from scripts.experiment_harness.file_pin import pin_file
from scripts.experiment_harness.mederium import PRODUCT_CONTRACT

BASE = "d5d8dc41d2328e729e218e6a3c047b9b45bde7ac"
TARGET = "x86_64-pc-windows-msvc"
NAME = "mederium-experiment-dev.exe"
PRODUCT_VERSION = "0.1.0"
SCHEMA = 52
HEX = re.compile(r"[0-9a-f]{64}\Z")


@dataclass(frozen=True)
class Worker:
    path: Path
    build: str
    product_version: str
    schema: int
    _pin: BinaryIO | None = field(default=None, repr=False)

    def launch_path(self):
        check(self._pin is not None and not self._pin.closed, "WorkerRecordRequired")
        return self.path


@contextmanager
def verified_worker(binary, record):
    # The operator supplies a maintainer-controlled record independently from
    # the candidate executable. A digest is an identity check, not a signature.
    check(record is not None, "WorkerRecordRequired")
    check(os.name == "nt", "UnsupportedPlatform")
    path = Path(binary)
    check(path.is_absolute() and path.name.lower() == NAME, "WorkerBinaryInvalid")
    try:
        with pin_file(Path(record)) as stream:
            value = read_json(stream.read(8193))
    except (OSError, ValueError, RecursionError):
        raise HarnessError("WorkerRecordInvalid") from None
    expected = {"version": 1, "gitSha": BASE, "target": TARGET, "features": ["experiment-dev"],
                "definitionContract": PRODUCT_CONTRACT, "productVersion": PRODUCT_VERSION,
                "schema": SCHEMA}
    check(isinstance(value, dict)
          and value == expected | {"binarySha256": value.get("binarySha256"),
                                   "compatibleBuild": value.get("compatibleBuild")}
          and type(value["schema"]) is int and type(value["version"]) is int
          and all(isinstance(value[key], str) and HEX.fullmatch(value[key])
                  for key in ("binarySha256", "compatibleBuild")), "WorkerRecordInvalid")
    with ExitStack() as stack:
        try:
            stream = stack.enter_context(pin_file(path))
            fingerprint = hashlib.file_digest(stream, "sha256").hexdigest()
        except OSError:
            raise HarnessError("WorkerBinaryInvalid") from None
        check(fingerprint == value["binarySha256"], "WorkerBinaryDigestMismatch")
        yield Worker(path, value["compatibleBuild"], value["productVersion"], value["schema"], stream)
