"""Frozen experiment plans and an external journal; no product-state access."""

import hashlib
import json
import os
import sqlite3
import time
import uuid
from contextlib import ExitStack, closing, contextmanager
from dataclasses import dataclass
from pathlib import Path


class HarnessError(Exception):
    def __init__(self, code):
        super().__init__(code)
        self.code = code


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                      allow_nan=False).encode("utf-8")


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def read_json(data):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate JSON key")
            result[key] = value
        return result

    def nonfinite(_):
        raise ValueError("nonfinite JSON number")

    return json.loads(data.decode("utf-8"), object_pairs_hook=unique, parse_constant=nonfinite)


def strict(value, required, optional=()):
    if not isinstance(value, dict) or not set(required) <= value.keys() <= set(required) | set(optional):
        raise HarnessError("InvalidDefinition")


def integer(value, lower=0, upper=2**31 - 1):
    if type(value) is not int or not lower <= value <= upper:
        raise HarnessError("InvalidDefinition")
    return value


def identifier(value):
    try:
        parsed = uuid.UUID(value)
        if parsed.int and str(parsed) == value:
            return value
    except (AttributeError, TypeError, ValueError):
        pass
    raise HarnessError("InvalidIdentifier")


@dataclass(frozen=True)
class FrozenPlan:
    encoded: bytes
    digest: str

    @property
    def value(self):
        return read_json(self.encoded)


def validate(plan):
    strict(plan, ("version", "experimentId", "adapter", "unit", "mode", "setup",
                  "policy", "phases", "resources", "evaluation", "retention"))
    if type(plan["version"]) is not int or plan["version"] != 1:
        raise HarnessError("UnsupportedSchema")
    identifier(plan["experimentId"])
    for key in ("adapter", "unit"):
        if not isinstance(plan[key], str) or not plan[key].isascii() or not 1 <= len(plan[key]) <= 48:
            raise HarnessError("InvalidDefinition")
    if plan["mode"] not in ("fake", "https"):
        raise HarnessError("ExternalUseDisabled")
    if plan["retention"] != "local-private" or not isinstance(plan["setup"], dict):
        raise HarnessError("InvalidDefinition")
    strict(plan["resources"], ("mode",))
    modes = ("unrestricted", "monitored-shared", "exclusive")
    if plan["mode"] == "fake" and plan["resources"]["mode"] != "unrestricted":
        if not isinstance(plan["phases"], list) or not plan["phases"] or not all(
                isinstance(phase, dict) and isinstance(phase.get("options"), dict)
                and isinstance(phase["options"].get("fakeGrant"), dict)
                and "resource" in phase["options"]["fakeGrant"] for phase in plan["phases"]):
            raise HarnessError("UnsupportedResourceCondition")
    if plan["resources"]["mode"] not in modes:
        raise HarnessError("UnsupportedResourceCondition")
    evaluation = plan["evaluation"]
    if not isinstance(evaluation, list) or not all(isinstance(item, str) for item in evaluation):
        raise HarnessError("InvalidDefinition")
    Policy(plan["policy"])
    phases = plan["phases"]
    if not isinstance(phases, list) or not 1 <= len(phases) <= 128:
        raise HarnessError("InvalidDefinition")
    previous = 0
    for phase in phases:
        strict(phase, ("target",), ("options", "change"))
        previous = integer(phase["target"], previous + 1)
        for key in ("options", "change"):
            if key in phase and not isinstance(phase[key], dict):
                raise HarnessError("InvalidDefinition")
    encoded = canonical(plan)
    if len(encoded) > 1024 * 1024:
        raise HarnessError("DefinitionTooLarge")
    return FrozenPlan(encoded, hashlib.sha256(encoded).hexdigest())


class Policy:
    def __init__(self, spec, records=None):
        strict(spec, ("kind",), ("threshold",))
        self.kind = spec["kind"]
        if self.kind in ("stop-after-consecutive", "stop-after-total"):
            self.threshold = integer(spec.get("threshold"), 1)
        elif self.kind in ("stop-first", "record-and-continue") and "threshold" not in spec:
            self.threshold = None
        else:
            raise HarnessError("InvalidPolicy")
        self.records = {} if records is None else records
        self.consecutive = 0
        self.total = len(self.records)

    def record(self, anomaly_id, classification, progress):
        if not anomaly_id or classification not in ("continuable", "blocking"):
            return False
        record = [classification, progress]
        if self.records.setdefault(anomaly_id, record) != record:
            raise HarnessError("AnomalyConflict")
        self.total = len(self.records)
        self.consecutive = sum(value == ["continuable", progress] for value in self.records.values())
        if classification == "blocking":
            return False
        if self.kind == "stop-first":
            return False
        if self.kind == "record-and-continue":
            return True
        count = self.consecutive if self.kind == "stop-after-consecutive" else self.total
        return count < self.threshold


def plan_record_path(journal_path):
    return journal_path.with_suffix(journal_path.suffix + ".plan.json")


def plan_record(plan, trial, fingerprint, storage=None, path=None, *, lineage=None):
    record = {"version": 1, "kind": "managedEvaluationPlan", "trialId": trial,
                      "experimentId": plan["experimentId"], "definitionDigest": fingerprint}
    if storage is not None:
        record.update(version=2, rootId=storage.root_id, journal=path.name)
        if lineage is not None:
            record["lineageDigest"] = digest(lineage)
    return canonical(record)


_PENDING_OPERATIONS = (
    "SELECT request,digest FROM operations WHERE status IN ('pending','accepted') ORDER BY rowid"
)


def _pending_requests(rows):
    result = []
    for raw, fingerprint in rows:
        if hashlib.sha256(raw).hexdigest() != fingerprint:
            raise HarnessError("OperationDigestMismatch")
        result.append(read_json(raw))
    return result


@dataclass(frozen=True)
class JournalSnapshot:
    trial: str
    plan_digest: str
    plan: dict
    state: dict
    requested_control: str | None
    pending_rows: tuple
    receipts: dict
    storage: object = None

    def snapshot(self):
        return self.state

    def control(self):
        return self.requested_control

    def lookup(self, label):
        operation, raw = self.receipts.get(label, (None, None))
        return operation, read_json(raw) if raw else None

    def pending(self):
        return _pending_requests(self.pending_rows)


class Journal:
    def __init__(self, path, *, readonly=False, storage=None):
        self.readonly = readonly
        self.storage = storage
        self.lineage = None
        if storage is not None:
            self.path = storage.journal(path)
        else:
            self.path = Path(path).absolute() if readonly else Path(path).resolve()

    def _journal_version(self, version):
        if (version == 3) != (self.storage is not None):
            raise HarnessError("StorageRootMismatch" if self.storage else "StorageRootRequired")
        self.managed = version in (2, 3)

    @classmethod
    @contextmanager
    def create(cls, path, plan, trial=None, lineage=None, *, managed=False, storage=None):
        from .file_pin import sqlite_sidecars

        journal = cls(path, storage=storage)
        path = journal.path if storage else Path(path)
        if storage and any(os.path.lexists(item) for item in (
                path.with_suffix(".sqlite.owner"), path.with_suffix(".sqlite.native"),
                *sqlite_sidecars(path))):
            raise HarnessError("TrialExists")
        managed = managed or storage is not None
        trial = identifier(trial) if trial is not None else str(uuid.uuid4())
        record = plan_record_path(path)
        if os.path.lexists(record):
            raise HarnessError("PlanRecordExists")
        try:
            with path.open("xb"):
                pass
        except FileExistsError:
            raise HarnessError("TrialExists") from None
        try:
            with closing(sqlite3.connect(path)) as db, db:
                db.executescript("""
                    PRAGMA application_id=1296386098;
                    CREATE TABLE run (
                        id INTEGER PRIMARY KEY CHECK(id=1), definition BLOB NOT NULL,
                        digest TEXT NOT NULL, trial TEXT NOT NULL,
                        snapshot BLOB NOT NULL, command TEXT CHECK(command IN ('pause','stop'))
                    );
                    CREATE TABLE operations (
                        label TEXT PRIMARY KEY, id TEXT NOT NULL UNIQUE,
                        request BLOB NOT NULL, digest TEXT NOT NULL,
                        status TEXT NOT NULL CHECK(status IN ('pending','accepted','completed','rejected')), response BLOB
                    );
                """)
                snapshot = {"state": "Initialized", "phase": 0, "completedPhases": [],
                            "progress": 0, "revision": 0, "history": [], "anomalies": {},
                            "lineage": lineage, "artifacts": {}, "started": False}
                db.execute(f"PRAGMA user_version={3 if storage else 2 if managed else 1}")
                db.execute("INSERT INTO run VALUES(1,?,?,?,?,NULL)",
                           (plan.encoded, plan.digest, trial, canonical(snapshot)))
                if managed:
                    encoded = plan_record(plan.value, trial, plan.digest, storage, path, lineage=lineage)
                    if storage:
                        db.execute("CREATE TABLE storage_binding (digest TEXT NOT NULL)")
                        db.execute("INSERT INTO storage_binding VALUES(?)",
                                   (hashlib.sha256(encoded).hexdigest(),))
                    try:
                        with record.open("xb") as stream:
                            stream.write(encoded)
                            stream.flush()
                            os.fsync(stream.fileno())
                    except FileExistsError:
                        raise HarnessError("PlanRecordExists") from None
            with journal:
                yield journal
        except sqlite3.Error:
            raise HarnessError("JournalUnavailable") from None

    def inspect(self, pins, *, required=False):
        """Inspect launch policy before any connection may recover the journal."""
        from .file_pin import pin_file

        self._path_pin = pins.enter_context(pin_file(self.path, share_write=True))
        version, _ = self._sqlite_header()
        self._journal_version(version)
        self._inspected = (version, None)
        if self.managed:
            self._read_settled()
            self._inspected = (version, (self.trial, self.plan_digest))
        # A legacy v1 trial may require recovery before its plan can be read.
        # Its existing on-disk format and absence of a plan record select
        # legacy recovery, only if the caller did not request management.
        self.check_plan_record(pins, required=required)

    def read_current(self, command, phase=None):
        """Capture committed journal data and release SQLite before verification."""
        return self._read_settled(lambda view: self._capture_snapshot(view, command, phase))

    def _capture_snapshot(self, view, command, phase):
        if self._inspected[1] != (self.trial, self.plan_digest):
            raise HarnessError("JournalChanged")
        raw, control = view.execute("SELECT snapshot,command FROM run WHERE id=1").fetchone()
        state = read_json(raw)
        pending = tuple(view.execute(_PENDING_OPERATIONS)) if command in ("status", "report") else ()
        receipts = {}
        if command == "events":
            rows = view.execute("SELECT label,id,response FROM operations WHERE label GLOB ?",
                                (f"{phase}:events:*",))
            receipts = {label: (operation, response) for label, operation, response in rows}
        elif command == "artifacts" or (command == "report" and state["state"] == "Completed"):
            rows = view.execute("SELECT label,id,response FROM operations")
            receipts = {label: (operation, response) for label, operation, response in rows}
        return JournalSnapshot(self.trial, self.plan_digest, self.plan, state, control, pending, receipts, self.storage)

    def _read_settled(self, evaluate=None):
        from .file_pin import require_settled, sqlite_rollback_guard

        deadline = time.monotonic() + 1.0
        while True:
            try:
                # Guard the rollback-mode check until SQLite owns a genuine
                # read transaction. A WAL transition cannot race this handoff.
                with ExitStack() as driver:
                    with sqlite_rollback_guard(self._path_pin):
                        version, header = self._sqlite_header()
                        if version != self._inspected[0]:
                            raise HarnessError("JournalChanged")
                        if header[18:20] != b"\x01\x01":
                            raise HarnessError("SourceJournalUnsettled")
                        require_settled(self.path)
                        view = driver.enter_context(closing(sqlite3.connect(
                            self.path.as_uri() + "?mode=ro&cache=private&vfs=win32", uri=True, timeout=0)))
                        view.execute("BEGIN")
                        self._read_plan(view)
                    # SQLite now holds the snapshot until the read-only
                    # connection closes. No generation guessing is needed.
                    return evaluate(view) if evaluate is not None else None
            except HarnessError as error:
                if error.code != "SourceJournalUnsettled":
                    raise
            except sqlite3.Error as error:
                code = getattr(error, "sqlite_errorcode", 0) & 0xff
                if code not in (sqlite3.SQLITE_BUSY, sqlite3.SQLITE_LOCKED, sqlite3.SQLITE_READONLY):
                    raise
            if time.monotonic() >= deadline:
                raise HarnessError("SourceJournalUnsettled")
            time.sleep(0.025)

    def _sqlite_header(self):
        self._path_pin.seek(0)
        header = self._path_pin.read(100)
        if len(header) != 100 or header[:16] != b"SQLite format 3\x00":
            raise HarnessError("UnsupportedJournal")
        # SQLite stores user_version and application_id as big-endian
        # integers in page 1. Reading the header cannot trigger recovery.
        version = int.from_bytes(header[60:64], "big")
        application = int.from_bytes(header[68:72], "big")
        if application != 1296386098 or version not in (1, 2, 3):
            raise HarnessError("UnsupportedJournal")
        return version, header

    def _read_plan(self, db):
        raw, self.plan_digest, self.trial = db.execute(
            "SELECT definition,digest,trial FROM run WHERE id=1").fetchone()
        if hashlib.sha256(raw if isinstance(raw, bytes) else raw.encode()).hexdigest() != self.plan_digest:
            raise HarnessError("DefinitionDigestMismatch")
        self.plan = read_json(raw)
        identifier(self.trial)
        if self.storage is not None:
            raw_snapshot, = db.execute("SELECT snapshot FROM run WHERE id=1").fetchone()
            snapshot = read_json(raw_snapshot)
            if not isinstance(snapshot, dict) or "lineage" not in snapshot:
                raise HarnessError("StorageRootMismatch")
            self.lineage = snapshot["lineage"]
            expected = plan_record(self.plan, self.trial, self.plan_digest, self.storage, self.path,
                                   lineage=self.lineage)
            if db.execute("SELECT digest FROM storage_binding").fetchall() != [
                    (hashlib.sha256(expected).hexdigest(),)]:
                raise HarnessError("StorageRootMismatch")
            if self.plan.get("mode") != "fake":
                raise HarnessError("StorageRootOfflineOnly")

    def __enter__(self):
        try:
            if self.readonly:
                from .file_pin import pin_file, readonly_database
                self.read_pins = ExitStack()
                stream = self.read_pins.enter_context(pin_file(self.path))
                self._path_pin = stream
                version, header = self._sqlite_header()
                self._journal_version(version)
                if header[18:20] != b"\x01\x01":
                    raise HarnessError("SourceJournalUnsettled")
                self.db = self.read_pins.enter_context(readonly_database(self.path))
            else:
                inspected = getattr(self, "_inspected", None)
                if inspected:
                    version, _ = self._sqlite_header()
                    if version != inspected[0]:
                        raise HarnessError("JournalChanged")
                    if self.managed:
                        self._read_settled()
                        if inspected[1] != (self.trial, self.plan_digest):
                            raise HarnessError("JournalChanged")
                if not inspected:
                    from .file_pin import pin_file
                    with pin_file(self.path, share_write=True) as stream:
                        self._path_pin = stream
                        version, _ = self._sqlite_header()
                        self._journal_version(version)
                self.db = sqlite3.connect(self.path.as_uri() + "?mode=rw", uri=True)
                self.db.execute("PRAGMA synchronous=FULL")
            application = self.db.execute("PRAGMA application_id").fetchone()[0]
            version = self.db.execute("PRAGMA user_version").fetchone()[0]
            if application != 1296386098 or version not in (1, 2, 3):
                raise HarnessError("UnsupportedJournal")
            self._journal_version(version)
            self._read_plan(self.db)
            inspected = getattr(self, "_inspected", None)
            if inspected and (version != inspected[0] or inspected[1] not in
                              (None, (self.trial, self.plan_digest))):
                raise HarnessError("JournalChanged")
        except (OSError, sqlite3.Error, ValueError, TypeError, RecursionError, HarnessError) as error:
            if self.readonly:
                self.read_pins.close()
            elif hasattr(self, "db"):
                self.db.close()
            if isinstance(error, HarnessError):
                raise
            raise HarnessError("JournalUnavailable") from None
        return self

    def __exit__(self, *_):
        if self.readonly:
            self.read_pins.close()
        else:
            self.db.close()

    def check_plan_record(self, pins, *, required=False):
        from .file_pin import pin_file

        path = plan_record_path(self.path)
        if not self.managed:
            if os.path.lexists(path):
                raise HarnessError("ManagedPlanMismatch")
            if required:
                raise HarnessError("ManagedPlanRequired")
            return
        try:
            stream = pins.enter_context(pin_file(path))
            saved = stream.read(1025)
        except FileNotFoundError:
            raise HarnessError("ManagedPlanRequired") from None
        except OSError:
            raise HarnessError("ManagedPlanUnavailable") from None
        if saved != plan_record(self.plan, self.trial, self.plan_digest, self.storage, self.path,
                                lineage=self.lineage):
            raise HarnessError("StorageRootMismatch" if self.storage else "ManagedPlanMismatch")

    def snapshot(self):
        return read_json(self.db.execute("SELECT snapshot FROM run WHERE id=1").fetchone()[0])

    def save(self, *, clear_control=False, **values):
        snapshot = self.snapshot() | values
        with self.db:
            self.db.execute("UPDATE run SET snapshot=? WHERE id=1", (canonical(snapshot),))
            if clear_control:
                self.db.execute("UPDATE run SET command=NULL WHERE id=1")
        return snapshot

    def request_control(self, command):
        if command not in ("pause", "stop"):
            raise HarnessError("InvalidCommand")
        with self.db:
            cursor = self.db.execute(
                "UPDATE run SET command=? WHERE id=1 AND command IS NULL", (command,))
            if cursor.rowcount != 1:
                raise HarnessError("ControlPending")

    def control(self):
        return self.db.execute("SELECT command FROM run WHERE id=1").fetchone()[0]

    def lookup(self, label):
        row = self.db.execute("SELECT id,response FROM operations WHERE label=?", (label,)).fetchone()
        return (row[0], read_json(row[1]) if row[1] else None) if row else (None, None)

    def intent(self, label, method, params, revision):
        row = self.db.execute(
            "SELECT request,digest FROM operations WHERE label=?", (label,)).fetchone()
        if row:
            raw, fingerprint = row
            if hashlib.sha256(raw).hexdigest() != fingerprint:
                raise HarnessError("OperationDigestMismatch")
            request = read_json(raw)
            if request["method"] != method or request["params"] != params:
                raise HarnessError("OperationConflict")
            return request
        request = {"protocolVersion": 1, "trialId": self.trial, "operationId": str(uuid.uuid4()),
                   "method": method, "params": params}
        if revision is not None:
            request["expectedRevision"] = revision
        with self.db:
            self.db.execute("INSERT INTO operations VALUES(?,?,?,?,?,NULL)",
                            (label, request["operationId"], canonical(request), digest(request), "pending"))
        return request

    def accepted(self, operation):
        with self.db:
            self.db.execute("UPDATE operations SET status='accepted' WHERE id=? AND status='pending'",
                            (operation,))

    def finish(self, response):
        with self.db:
            self.db.execute("UPDATE operations SET status=?,response=? WHERE id=?",
                            (response["status"], canonical(response), response["operationId"]))

    def response(self, operation):
        row = self.db.execute("SELECT response FROM operations WHERE id=?", (operation,)).fetchone()
        return read_json(row[0]) if row and row[0] else None

    def pending(self):
        return _pending_requests(self.db.execute(_PENDING_OPERATIONS))

    @contextmanager
    def owner(self):
        """An OS-released lock; status/control callers only touch SQLite."""
        with self.path.with_suffix(self.path.suffix + ".owner").open("a+b") as lock:
            lock.seek(0)
            try:
                if os.name == "nt":
                    import msvcrt
                    msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                else:
                    import fcntl
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except OSError:
                raise HarnessError("AlreadyOwned") from None
            yield
