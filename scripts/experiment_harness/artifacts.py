"""Verify Phase 1 artifact references and complete cursor ranges."""

import hashlib
import stat

from .core import HarnessError, digest, identifier, read_json

PAGE_BYTES = 512 * 1024
MAX_PAGES = 256
MAX_CHECKPOINT_BYTES = 512 * 1024 * 1024


def check(condition, code):
    if not condition:
        raise HarnessError(code)


def read_verified(root, parts, fingerprint, limit, keep=True):
    path = root
    sha = hashlib.sha256()
    content = bytearray()
    size = 0
    try:
        for index, name in enumerate(parts):
            path = path / name
            data = path.lstat()
            reparse = getattr(data, "st_file_attributes", 0) & 1024
            type_check = stat.S_ISREG if index == len(parts) - 1 else stat.S_ISDIR
            check(not reparse and type_check(data.st_mode), "ArtifactPathInvalid")
        with path.open("rb") as stream:
            while chunk := stream.read(64 * 1024):
                size += len(chunk)
                check(size <= limit, "ArtifactTooLarge")
                sha.update(chunk)
                if keep:
                    content.extend(chunk)
    except OSError:
        raise HarnessError("ArtifactUnavailable") from None
    check(sha.hexdigest() == fingerprint, "ArtifactDigestMismatch")
    if not keep:
        return size
    try:
        value = read_json(content)
    except (ValueError, RecursionError):
        raise HarnessError("ArtifactInvalid") from None
    check(isinstance(value, dict), "ArtifactInvalid")
    return value


def observation(root, receipt, target):
    artifact = identifier(receipt.get("artifactId"))
    result = read_verified(root, ("observations", artifact + ".json"), receipt.get("digest"),
                           PAGE_BYTES)
    check(result.get("kind") == receipt.get("kind") == "observation"
          and result.get("completedTurns") == receipt.get("completedTurns") == target
          and result.get("artifactId") == artifact
          and result.get("eventWatermark") == receipt.get("eventWatermark"), "ObservationMismatch")
    return result


def capture(root, receipt):
    artifact = identifier(receipt.get("artifactId"))
    result = read_verified(root, ("captures", artifact + ".json"), receipt.get("digest"), PAGE_BYTES)
    check(receipt.get("kind") == "capturePage"
          and all(key == "digest" or key in result and result[key] == value
                  for key, value in receipt.items()), "CaptureMismatch")
    return result


def checkpoint(root, receipt, experiment, trial, target):
    artifact = identifier(receipt.get("artifactId"))
    result = read_verified(root, ("checkpoints", artifact, "manifest.json"), receipt.get("digest"),
                           64 * 1024)
    check(result.get("kind") == receipt.get("kind") == "checkpoint"
          and result.get("artifactId") == artifact
          and result.get("experimentId") == experiment and result.get("originTrialId") == trial
          and result.get("completedTurns") == receipt.get("completedTurns") == target
          and result.get("eventWatermark") == receipt.get("eventWatermark")
          and result.get("journalWatermark") == receipt.get("journalWatermark")
          and result.get("version") == 1 and result.get("generation") == 2
          and bool(result.get("compatibleBuild")), "CheckpointMismatch")
    files = result.get("files")
    check(isinstance(files, list) and len(files) == 1 and isinstance(files[0], dict)
          and files[0].get("name") == "state.sqlite", "CheckpointMismatch")
    file = files[0]
    size = read_verified(root, ("checkpoints", artifact, "state.sqlite"), file.get("digest"),
                         MAX_CHECKPOINT_BYTES, keep=False)
    check(size == file.get("bytes"), "CheckpointMismatch")
    return result


class CaptureSet:
    def __init__(self, scope):
        self.scope = scope
        self.cursor = 0
        self.source_count = None
        self.source_complete = True
        self.omitted = 0
        self.seen = set()
        self.source_sequence = None
        self.pages = 0
        self.done = False
        self.partial = None

    @property
    def complete(self):
        return self.done and self.source_complete and self.omitted == 0

    def add(self, page):
        code = "CaptureMismatch"
        entries, count = page.get("entries"), page.get("sourceCount")
        end = page.get("nextCursor")
        check(not self.done and self.pages < (512 if self.scope.get('formatVersion') == 2 else MAX_PAGES) and page.get("scope") == self.scope
              and type(count) is int and count >= 0 and self.source_count in (None, count)
              and page.get("after") == self.cursor and isinstance(entries, list)
              and len(entries) <= 128 and type(end) is int and end == self.cursor + len(entries)
              and end <= count and page.get("hasMore") is (end < count)
              and (end == count or bool(entries)) and type(page.get("sourceComplete")) is bool,
              code)
        self.source_count = count
        self.source_complete &= page["sourceComplete"]
        omitted = 0
        for cursor, entry in enumerate(entries, self.cursor + 1):
            check(isinstance(entry, dict), code)
            key, source, text = entry.get("id"), entry.get("sourceSequence"), entry.get("text")
            check(entry.get("cursor") == cursor and isinstance(key, str) and key not in self.seen
                  and type(source) is int and isinstance(entry.get("kind"), str), code)
            if self.source_sequence is not None:
                if self.scope["kind"] == "public":
                    check(source > self.source_sequence or (self.partial is not None and source == self.source_sequence), code)
                else:
                    check(source >= self.source_sequence, code)
            self.seen.add(key)
            self.source_sequence = source
            omission = entry.get("omitted")
            if omission is not None:
                check(omission in ("ByteLimit", "PossibleCredential") and text is None
                      and entry.get("digest") is None, code)
                omitted += 1
            else:
                check(isinstance(text, str), code)
                raw = text.encode("utf-8")
                check(len(raw) <= 64 * 1024 and hashlib.sha256(raw).hexdigest() == entry.get("digest"),
                      code)
            if self.scope.get("formatVersion") == 2:
                part, parts, original = entry.get("part"), entry.get("parts"), entry.get("sourceId")
                check(type(part) is int and type(parts) is int and 1 <= part <= parts
                      and isinstance(original, str), code)
                if self.partial is None:
                    check(part == 1, code)
                    self.partial = (original, parts, 1, entry.get("sourceDigest"), hashlib.sha256())
                stable, total, expected, source_hash, sha = self.partial
                check((stable, total, expected, source_hash) == (original, parts, part, entry.get("sourceDigest")), code)
                if text is not None:
                    sha.update(raw)
                if part == parts:
                    check(text is None or source_hash is None or sha.hexdigest() == source_hash, code)
                    self.partial = None
                else:
                    self.partial = (stable, total, expected + 1, source_hash, sha)
        check(end < count or self.partial is None, code)
        check(page.get("omittedRows") == omitted
              and page.get("complete") is (page["sourceComplete"] and omitted == 0 and end == count),
              code)
        self.omitted += omitted
        self.cursor = end
        self.pages += 1
        self.done = end == count


class EventRange:
    def __init__(self, experiment):
        self.experiment = experiment
        self.cursor = 0
        self.watermark = 0
        self.entries = []
        self.ids = set()

    def add(self, page):
        events, watermark = page.get("events"), page.get("watermark")
        code = "EventMismatch"
        check(isinstance(events, list) and type(watermark) is int and watermark >= self.watermark
              and self.cursor <= watermark and len(events) <= 128
              and page.get("nextCursor") == self.cursor + len(events) <= watermark
              and (bool(events) or self.cursor == watermark)
              and page.get("complete") is (page["nextCursor"] == watermark), code)
        for sequence, event in enumerate(events, self.cursor + 1):
            check(isinstance(event, dict) and event.get("seq") == sequence
                  and isinstance(event.get("trialId"), str)
                  and event.get("eventId") == f"{event['trialId']}:{sequence}"
                  and event["eventId"] not in self.ids and event.get("schemaVersion") == 1
                  and event.get("experimentId") == self.experiment
                  and isinstance(event.get("payload"), dict), code)
            unsigned = {key: value for key, value in event.items() if key != "digest"}
            check(digest(unsigned) == event.get("digest"), code)
            self.ids.add(event["eventId"])
        self.entries.extend(events)
        self.cursor = page["nextCursor"]
        self.watermark = watermark
