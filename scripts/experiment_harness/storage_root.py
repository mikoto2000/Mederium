"""Explicit Windows evaluation storage, independent of the default worker namespace."""
import hashlib
import os
import re
import sqlite3
import stat
import subprocess
from contextlib import closing
from dataclasses import dataclass
from pathlib import Path

from .core import HarnessError, read_json
from .file_pin import directory_identity, pin_directory, pin_file, sqlite_sidecars

ROOT_RECORD = ".mederium-evaluation-root.json"
NAMESPACES = ("journals", "experiments", "admission", "exports")
FILENAME = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}(?:\.[a-zA-Z0-9]{1,16})+")
# Keep the staged checkpoint and its SQLite sidecar within MAX_PATH.
MAX_CHECKPOINT_SUFFIX = (
    "/experiments/00000000-0000-0000-0000-000000000000"
    "/trials/00000000-0000-0000-0000-000000000000"
    "/checkpoints/00000000-0000-0000-0000-000000000000.staging/state.sqlite-journal"
)
MAX_ROOT_UNITS = 259 - len(MAX_CHECKPOINT_SUFFIX)
MAX_FILE_NAME = 96
RESERVED = re.compile(r"(?:CON|PRN|AUX|NUL|CONIN\$|CONOUT\$|COM[0-9¹²³]|LPT[0-9¹²³])(?:\.|$)", re.IGNORECASE)


def root_argument(path):
    if os.name != "nt":
        raise HarnessError("UnsupportedPlatform")
    path = Path(path)
    if (not re.fullmatch(r"[A-Za-z]:", path.drive) or not path.is_absolute()
            or path == Path(path.anchor) or len(str(path).encode("utf-16-le")) // 2 > MAX_ROOT_UNITS
            or any(
                part.endswith((".", " ")) or ":" in part or RESERVED.match(part)
                for part in path.parts[1:])):
        raise HarnessError("StorageRootInvalid")
    return path


def scoped_file(directory, path, *, journal=False):
    path = Path(path)
    if (path.parent != directory or str(path.parent) != str(directory)
            or len(path.name) > MAX_FILE_NAME or not FILENAME.fullmatch(path.name) or RESERVED.match(path.name)
            or (journal and not path.name.endswith(".sqlite"))):
        raise HarnessError("StoragePathOutsideNamespace")
    return path


def plain_existing(path, *, required=False):
    try:
        info = path.lstat()
    except FileNotFoundError:
        if required:
            raise HarnessError("StorageArtifactMissing") from None
        return
    if (not stat.S_ISREG(info.st_mode) or info.st_file_attributes & 0x400
            or path.stat().st_nlink != 1):
        raise HarnessError("StorageArtifactInvalid")


@dataclass(frozen=True)
class StorageRoot:
    path: Path
    root_id: str

    @classmethod
    def prepare(cls, path, worker):
        try:
            process = subprocess.run(
                [str(worker.launch_path()), "--prepare-storage-root", str(path)],
                stdin=subprocess.DEVNULL, capture_output=True, timeout=10,
            )
        except (OSError, subprocess.TimeoutExpired):
            raise HarnessError("StorageRootUnavailable") from None
        if process.returncode != 0:
            raise HarnessError("StorageRootUnavailable")

    @classmethod
    def open(cls, path, pins):
        from .core import identifier

        try:
            directory = pins.enter_context(pin_directory(path))
            canonical = path.resolve(strict=True)
            if str(path) != str(canonical):
                raise HarnessError("StorageRootInvalid")
            marker = path / ROOT_RECORD
            plain_existing(marker, required=True)
            record = read_json(pins.enter_context(pin_file(marker)).read(4097))
            if (not isinstance(record, dict) or record != {"version": 2, "rootId": record["rootId"], "path": str(path),
                           "directoryId": directory_identity(directory)}
                    or type(record["version"]) is not int):
                raise HarnessError("StorageRootMismatch")
            for namespace in NAMESPACES:
                pins.enter_context(pin_directory(path / namespace))
            root_id = identifier(record["rootId"])
            directory = path / "admission"
            ledger = directory / "budget-v1.sqlite"
            for required in (ledger, directory / "budget-v1.initialized"):
                plain_existing(required, required=True)
            pins.enter_context(pin_file(ledger, share_write=True))
            try:
                with closing(sqlite3.connect(ledger.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
                    db.execute("PRAGMA trusted_schema=OFF")
                    saved = db.execute("SELECT version,root_id FROM experiment_admission_storage").fetchall()
            except sqlite3.Error:
                raise HarnessError("StorageAdmissionMismatch") from None
            if saved != [(1, root_id)]:
                raise HarnessError("StorageAdmissionMismatch")
            return cls(path, root_id)
        except (OSError, ValueError, TypeError, KeyError, RecursionError):
            raise HarnessError("StorageRootUnavailable") from None

    def journal(self, path):
        from .core import plan_record_path

        path = scoped_file(self.path / "journals", path, journal=True)
        for target in (path, plan_record_path(path), path.with_suffix(".sqlite.owner"),
                       path.with_suffix(".sqlite.native"), *sqlite_sidecars(path)):
            plain_existing(target)
        return path

    def output(self, path):
        return scoped_file(self.path / "exports", path)

    def outbox(self, path, pins):
        expected = self.path / "exports" / "outbox"
        if path != expected or str(path) != str(expected):
            raise HarnessError("StoragePathOutsideNamespace")
        pins.enter_context(pin_directory(expected))
        return expected

    def worker_arguments(self, journal):
        from .core import plan_record

        record = plan_record(journal.plan, journal.trial, journal.plan_digest, self, journal.path,
                             lineage=journal.lineage)
        return ["--storage-root", str(self.path), journal.path.name,
                hashlib.sha256(record).hexdigest()]
